import { describeError, IpcError } from "../ipc/client";
import type { CustomTheme, HtmlAsset } from "../ipc/types";
import { slotRgba } from "../constants/themes";
import { assetNameFromSrc, fontFileUrl, themeBgUrl } from "./assetUrl";
import { blobToDataUrl, inlineImages, prepareExportImages } from "./noteImage";

const FONT_STYLE_ID = "dd-ui-font";
const CSS_URL_ALL = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)]*))\s*\)/gi;
const WOFF2_URL = /url\(\s*(?:"([^"]+\.woff2)"|'([^']+\.woff2)'|([^)\s]+\.woff2))\s*\)/i;

// 估算的单文件体积超过这个值时，导出框默认勾选“分离资源文件”。
export const HTML_EXPORT_LARGE_BYTES = 10 * 1024 * 1024;

export interface HtmlExportContext {
  width: number;
  title: string;
  lang: string;
  theme: string;
  scheme: string;
  motion: string;
  indent: boolean;
  custom: CustomTheme | null;
}

export interface HtmlExportBundle {
  html?: string;
  zipHtml?: string;
  assets: HtmlAsset[];
  bytes: number;
}

export interface HtmlExportOptions {
  single?: boolean;
  zip?: boolean;
}

export async function buildHtmlExport(
  card: HTMLElement,
  context: HtmlExportContext,
  options: HtmlExportOptions = { single: true, zip: true },
): Promise<HtmlExportBundle> {
  const baseCss = await collectStyles();
  const assets = new Map<string, HtmlAsset>();

  let zipHtml: string | undefined;
  if (options.zip) {
    // 分离版本在图片/媒体被内联之前克隆，保留可拆分的原始文件引用。
    const zipCard = card.cloneNode(true) as HTMLElement;
    rewriteMedia(zipCard, assets);
    zipHtml = await buildDocument(zipCard, context, "zip", baseCss, assets);
  }

  let html: string | undefined;
  if (options.single) {
    await prepareExportImages(card, context.width);
    await inlineImages(card);
    await inlineMedia(card);
    html = await buildDocument(card, context, "single", baseCss, null);
  }

  return {
    html,
    zipHtml,
    assets: [...assets.values()],
    bytes: html ? new Blob([html]).size : 0,
  };
}

async function buildDocument(
  root: HTMLElement,
  context: HtmlExportContext,
  mode: "single" | "zip",
  baseCss: string,
  assets: Map<string, HtmlAsset> | null,
): Promise<string> {
  root.style.width = `min(100%, ${context.width}px)`;
  // 导出的 HTML 保留当前主题的透明度；图片导出才需要压平成不透明。
  if (context.custom) {
    root.style.setProperty("--c-surface", slotRgba(context.custom.surface));
    root.style.setProperty("--c-surface-1", slotRgba(context.custom.card));
    root.style.setProperty("--c-surface-2", slotRgba(context.custom.inset));
    root.style.setProperty("--c-scrim", slotRgba(context.custom.scrim));
  }
  const rootStyle = (document.documentElement.getAttribute("style") ?? "")
    .replace(/--c-theme-bg\s*:[^;]*;?/g, "")
    .trim();
  const themeCss = await backgroundCss(context, mode, assets);
  const fontFaces = await fontFacesCss(context, mode, assets);
  const indentCss = context.indent
    ? ".export-card .preview p, .export-card .vditor-reset p { text-indent: 2em; }"
    : "";
  const exportCss = `
html, body { height: auto; min-height: 100%; overflow: auto; }
body { min-height: 100vh; margin: 0; padding: clamp(12px, 3vw, 24px); }
.export-card { width: min(100%, ${context.width}px) !important; margin: 0 auto; }
${indentCss}`;
  const attributes = [
    `lang="${escapeHtml(context.lang)}"`,
    context.theme ? `data-theme="${escapeHtml(context.theme)}"` : "",
    context.scheme ? `data-scheme="${escapeHtml(context.scheme)}"` : "",
    context.motion ? `data-motion="${escapeHtml(context.motion)}"` : "",
    // 自定义主题的颜色是根节点内联变量。写回 style 属性才能压过 :root 的默认值。
    rootStyle ? `style="${escapeHtml(rootStyle)}"` : "",
  ]
    .filter(Boolean)
    .join(" ");

  return `<!doctype html>
<html ${attributes}>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(context.title)}</title>
<style>
${baseCss}
${themeCss}
${fontFaces}
${exportCss}
</style>
</head>
<body>
${root.outerHTML}
</body>
</html>`;
}

async function collectStyles(): Promise<string> {
  const cache = new Map<string, string | null>();
  const parts: string[] = [];
  for (const sheet of Array.from(document.styleSheets)) {
    const owner = sheet.ownerNode;
    if (owner instanceof HTMLElement && owner.id === FONT_STYLE_ID) continue;
    try {
      for (const rule of Array.from(sheet.cssRules)) {
        const base = sheet.href ?? katexFallbackBase(rule.cssText) ?? document.baseURI;
        parts.push(await inlineCssResources(rule.cssText, base, cache));
      }
    } catch {
      // 跨域样式表读不到规则，跳过；应用自身的样式都是同源的。
    }
  }
  return parts.join("\n");
}

// 样式表里的相对地址（典型是 KaTeX 的 fonts/*.woff2）在导出文件里会找错目录。
// 同源资源一律转成 data URI；字体只保留体积最小的 woff2 一档。
async function inlineCssResources(
  cssText: string,
  base: string,
  cache: Map<string, string | null>,
): Promise<string> {
  if (cssText.trimStart().startsWith("@font-face")) {
    const match = WOFF2_URL.exec(cssText);
    if (match) {
      const raw = (match[1] ?? match[2] ?? match[3] ?? "").trim();
      const url = resolveCssUrl(raw, base);
      const data = url ? await cssDataUrl(url, cache) : null;
      if (data) {
        return cssText.replace(
          /src\s*:[^;}]+/i,
          `src:url("${escapeCssUrl(data)}") format("woff2")`,
        );
      }
      return cssText;
    }
  }

  const resolved = new Map<string, string | null>();
  for (const match of cssText.matchAll(CSS_URL_ALL)) {
    const raw = (match[1] ?? match[2] ?? match[3] ?? "").trim();
    if (!raw || raw.startsWith("data:") || raw.startsWith("#")) continue;
    const url = resolveCssUrl(raw, base);
    if (!url || !isSameOrigin(url)) continue;
    if (!resolved.has(url)) resolved.set(url, await cssDataUrl(url, cache));
  }
  if (resolved.size === 0) return cssText;

  return cssText.replace(CSS_URL_ALL, (whole, doubleQuoted, singleQuoted, bare) => {
    const raw = String(doubleQuoted ?? singleQuoted ?? bare ?? "").trim();
    if (!raw || raw.startsWith("data:") || raw.startsWith("#")) return whole;
    const url = resolveCssUrl(raw, base);
    const data = url ? resolved.get(url) : null;
    return data ? `url("${escapeCssUrl(data)}")` : whole;
  });
}

// 若 KaTeX 样式是被内联成 <style> 的，CSSOM 没有 href，字体相对地址会丢失基准。
function katexFallbackBase(cssText: string): string | null {
  if (!cssText.includes("KaTeX_")) return null;
  return new URL("/vditor/dist/js/katex/katex.min.css", window.location.href).href;
}

function resolveCssUrl(raw: string, base: string): string | null {
  try {
    return new URL(raw, base).href;
  } catch {
    return null;
  }
}

function isSameOrigin(url: string): boolean {
  try {
    return new URL(url).origin === window.location.origin;
  } catch {
    return false;
  }
}

async function cssDataUrl(
  url: string,
  cache: Map<string, string | null>,
): Promise<string | null> {
  if (cache.has(url)) return cache.get(url) ?? null;
  const data = await fetchOptionalDataUrl(url);
  cache.set(url, data);
  return data;
}

async function backgroundCss(
  context: HtmlExportContext,
  mode: "single" | "zip",
  assets: Map<string, HtmlAsset> | null,
): Promise<string> {
  const name = context.custom?.background;
  if (!name) return "";
  const url = themeBgUrl(name);
  if (!url) return "";
  let value: string;
  if (mode === "single") {
    const dataUrl = await fetchOptionalDataUrl(url);
    if (!dataUrl) return "";
    value = dataUrl;
  } else {
    addAsset(assets, "theme", name);
    value = `assets/${name}`;
  }
  return `html { --c-theme-bg: url("${escapeCssUrl(value)}"); }`;
}

async function fontFacesCss(
  context: HtmlExportContext,
  mode: "single" | "zip",
  assets: Map<string, HtmlAsset> | null,
): Promise<string> {
  const fonts = context.custom?.fonts ?? [];
  const rules: string[] = [];
  for (const [index, font] of fonts.entries()) {
    const url = fontFileUrl(font.name);
    if (!url) continue;
    let value: string;
    if (mode === "single") {
      const dataUrl = await fetchOptionalDataUrl(url);
      if (!dataUrl) continue;
      value = dataUrl;
    } else {
      addAsset(assets, "font", font.name);
      value = `assets/${font.name}`;
    }
    rules.push(
      `@font-face{font-family:"DD-UI-${index + 1}";src:url("${escapeCssUrl(value)}");font-display:swap;}`,
    );
  }
  return rules.join("\n");
}

function rewriteMedia(root: HTMLElement, assets: Map<string, HtmlAsset>): void {
  for (const node of root.querySelectorAll<HTMLElement>("img, audio, video, source")) {
    const src = node.getAttribute("src");
    if (!src || src.startsWith("data:")) continue;
    const name = assetNameFromSrc(src);
    if (!name) continue;
    addAsset(assets, "asset", name);
    node.setAttribute("src", `assets/${name}`);
  }
  for (const video of root.querySelectorAll<HTMLVideoElement>("video[poster]")) {
    const poster = video.getAttribute("poster");
    if (!poster) continue;
    const name = assetNameFromSrc(poster);
    if (!name) continue;
    addAsset(assets, "asset", name);
    video.setAttribute("poster", `assets/${name}`);
  }
}

async function inlineMedia(root: HTMLElement): Promise<void> {
  const nodes = [...root.querySelectorAll<HTMLElement>("audio, video, source")];
  await Promise.all(
    nodes.map(async (node) => {
      const src = node.getAttribute("src");
      if (src && !src.startsWith("data:")) {
        node.setAttribute("src", await fetchAsDataUrl(src));
      }
      if (node instanceof HTMLVideoElement) {
        const poster = node.getAttribute("poster");
        if (poster && !poster.startsWith("data:")) {
          node.setAttribute("poster", await fetchAsDataUrl(poster));
        }
      }
    }),
  );
}

async function fetchAsDataUrl(url: string): Promise<string> {
  try {
    return await fetchBlobDataUrl(url);
  } catch (err) {
    throw new IpcError(
      "export_html",
      "无法读取导出所需的文件",
      `${url}\n${describeError(err)}`,
    );
  }
}

async function fetchOptionalDataUrl(url: string): Promise<string | null> {
  try {
    return await fetchBlobDataUrl(url);
  } catch (err) {
    // 背景图或字体文件缺失时退回默认外观，不让整次导出失败。
    console.warn("[export] html theme asset skipped", url, err);
    return null;
  }
}

async function fetchBlobDataUrl(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  return blobToDataUrl(await response.blob());
}

function addAsset(
  assets: Map<string, HtmlAsset> | null,
  kind: HtmlAsset["kind"],
  name: string,
): void {
  assets?.set(`${kind}:${name}`, { name, kind });
}

function escapeCssUrl(value: string): string {
  return value.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
