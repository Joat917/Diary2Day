use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

const TITLE_LIMIT: usize = 100;
const PREVIEW_LIMIT: usize = 300;

pub fn derive_title(content: &str) -> String {
    let visible = visible_text(content);
    for raw in visible.lines() {
        let line = raw.trim();
        if !line.is_empty() {
            return truncate_chars(line, TITLE_LIMIT);
        }
    }
    String::new()
}

// 显式标题也只保留可见文字，避免旧数据把图片/音视频源码当标题显示。
pub fn clean_title(text: &str) -> String {
    truncate_chars(visible_text(text).trim(), TITLE_LIMIT)
}

pub fn preview(content: &str) -> String {
    preview_clean(&visible_text(content))
}

fn preview_clean(content: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in content.chars() {
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
        if out.chars().count() >= PREVIEW_LIMIT * 2 {
            break;
        }
    }
    truncate_chars(&out, PREVIEW_LIMIT)
}

pub fn preview_around(content: &str, needle: &str) -> String {
    let visible = visible_text(content);
    if needle.is_empty() {
        return preview_clean(&visible);
    }
    let lower = visible.to_lowercase();
    let lower_needle = needle.to_lowercase();
    let Some(byte_pos) = lower.find(&lower_needle) else {
        return preview_clean(&visible);
    };
    let char_pos = visible[..byte_pos].chars().count();
    let chs: Vec<char> = visible.chars().collect();
    let half = PREVIEW_LIMIT / 2;
    let start = char_pos.saturating_sub(half);
    let end = (start + PREVIEW_LIMIT).min(chs.len());
    let mut snippet: String = chs[start..end].iter().collect();
    snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    if start > 0 {
        snippet.insert(0, '…');
    }
    if end < chs.len() {
        snippet.push('…');
    }
    snippet
}

// Markdown -> 可见文字：去掉标题/列表/强调/链接等标记与图片、音视频源码，
// 保留代码块里的原始内容。
fn visible_text(content: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut out = String::with_capacity(content.len());
    let mut image_depth = 0usize;
    for event in Parser::new_ext(content, options) {
        match event {
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(TagEnd::Image) => image_depth = image_depth.saturating_sub(1),
            _ if image_depth > 0 => {}
            Event::Text(text)
            | Event::Code(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text) => out.push_str(&text),
            // 保留源码换行，标题才能只取第一行；预览与搜索片段会再折叠空白。
            Event::SoftBreak | Event::HardBreak => out.push('\n'),
            Event::Rule => out.push('\n'),
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::TableHead
                | TagEnd::TableRow,
            ) => out.push('\n'),
            Event::End(TagEnd::TableCell) => out.push(' '),
            _ => {}
        }
    }
    out
}

fn truncate_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    text.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_first_content_line() {
        assert_eq!(derive_title("# 标题\n\n正文"), "标题");
        assert_eq!(derive_title("\n\n- 第一条\n第二条"), "第一条");
        assert_eq!(derive_title("   "), "");
    }

    #[test]
    fn truncates_long_title() {
        let long = "字".repeat(120);
        assert_eq!(derive_title(&long).chars().count(), 100);
    }

    #[test]
    fn preview_folds_whitespace() {
        assert_eq!(preview("a\n\nb   c"), "a b c");
    }

    #[test]
    fn skips_media_only_lines_for_title() {
        let content = "![cover](ddasset://image/a.png)\n\n\
                      <audio controls src=\"ddasset://audio/b.mp3\"></audio>\n\n\
                      <VIDEO controls src=\"ddasset://video/c.mp4\"></VIDEO>\n\n\
                      真正的标题\n正文";
        assert_eq!(derive_title(content), "真正的标题");
        assert_eq!(preview(content), "真正的标题 正文");
    }

    #[test]
    fn strips_inline_media_but_keeps_text() {
        let content =
            "<video controls src=\"a.mp4\"></video>前文![图](https://example.com/x(1).png)后文";
        assert_eq!(derive_title(content), "前文后文");
        assert_eq!(preview(content), "前文后文");
    }

    #[test]
    fn preview_around_ignores_media_source() {
        let content = "![](ddasset://image/cover.png)\n\n前文 风景 后文";
        let snippet = preview_around(content, "风景");
        assert!(snippet.contains("风景"));
        assert!(!snippet.contains("ddasset"));
        assert!(!snippet.contains("!["));

        let hidden = preview_around(content, "cover.png");
        assert!(!hidden.contains("ddasset"));
        assert_eq!(hidden, "前文 风景 后文");
    }

    #[test]
    fn clean_title_drops_pure_media() {
        assert_eq!(clean_title("![x](ddasset://image/a.png)"), "");
        assert_eq!(clean_title("<audio src=\"a.mp3\"></audio>"), "");
        assert_eq!(clean_title("标题 ![x](a.png)"), "标题");
    }

    #[test]
    fn strips_markdown_markers() {
        let content = "## 标题\n\n**重点**和*斜体*、~~删除~~、`代码`、\
                       [链接](https://example.com/x)\n\n- 列表";
        assert_eq!(derive_title(content), "标题");
        assert_eq!(preview(content), "标题 重点和斜体、删除、代码、链接 列表");
    }

    #[test]
    fn keeps_code_block_text() {
        let content = "```\nlet p = *ptr;\n```\n\n正文";
        assert_eq!(preview(content), "let p = *ptr; 正文");
    }

    #[test]
    fn joins_table_cells() {
        let content = "| A | B |\n| --- | --- |\n| 1 | 2 |";
        assert_eq!(preview(content), "A B 1 2");
    }
}
