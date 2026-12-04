<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../i18n";
import { useBackLayer } from "../composables/useBackLayer";
import { formatBytes } from "../utils/date";
import type { ExportKind, ExportRequest, ExportTarget } from "../utils/exportOptions";

const props = defineProps<{
  open: boolean;
  mobile: boolean;
  width: number;
  canSeparate: boolean;
  defaultSeparate: boolean;
  resourceSize: number;
  singleSize: number;
}>();

const emit = defineEmits<{
  submit: [request: ExportRequest];
  cancel: [];
  widthChange: [width: number];
}>();

useBackLayer(
  () => props.open,
  () => emit("cancel"),
);

const kind = ref<ExportKind>("image");
const widthText = ref("640");
const separate = ref(false);
const dialog = ref<HTMLElement | null>(null);

watch(
  () => props.open,
  async (open) => {
    if (!open) return;
    kind.value = "image";
    widthText.value = String(props.width);
    separate.value = props.canSeparate && props.defaultSeparate;
    await nextTick();
    dialog.value?.focus();
  },
);

function normalizedWidth(): number {
  const parsed = Number(widthText.value);
  return Number.isFinite(parsed) ? Math.max(320, Math.round(parsed)) : props.width;
}

function commitWidth() {
  const value = normalizedWidth();
  widthText.value = String(value);
  emit("widthChange", value);
}

function toggleSeparate() {
  if (!props.canSeparate) return;
  separate.value = !separate.value;
}

function submit(target: ExportTarget) {
  const width = normalizedWidth();
  widthText.value = String(width);
  emit("submit", {
    kind: kind.value,
    target,
    width,
    separate: kind.value === "html" && props.canSeparate && separate.value,
  });

}

function onKeydown(event: KeyboardEvent) {
  if (!props.open) return;
  if (event.key === "Escape") {
    event.preventDefault();
    emit("cancel");
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="dialog">
      <div v-if="open" class="scrim" @click.self="emit('cancel')">
        <div
          ref="dialog"
          class="dialog"
          role="dialog"
          aria-modal="true"
          tabindex="-1"
          :aria-label="t('detail.export')"
        >
          <h2 class="title">{{ t("detail.export") }}</h2>

          <div class="segmented" role="tablist" :aria-label="t('detail.export')">
            <button
              class="segment"
              :class="{ on: kind === 'image' }"
              type="button"
              role="tab"
              :aria-selected="kind === 'image'"
              @click="kind = 'image'"
            >
              {{ t("detail.exportImageOption") }}
            </button>
            <button
              class="segment"
              :class="{ on: kind === 'html' }"
              type="button"
              role="tab"
              :aria-selected="kind === 'html'"
              @click="kind = 'html'"
            >
              HTML
            </button>
            <button
              class="segment"
              :class="{ on: kind === 'markdown' }"
              type="button"
              role="tab"
              :aria-selected="kind === 'markdown'"
              @click="kind = 'markdown'"
            >
              Markdown
            </button>
          </div>

          <div v-if="kind === 'image'" class="section">
            <label class="row">
              <span class="label">{{ t("me.exportWidth") }}</span>
              <span class="number-wrap">
                <input
                  v-model="widthText"
                  class="number"
                  type="number"
                  inputmode="numeric"
                  min="320"
                  step="1"
                  @change="commitWidth"
                />
                <span class="unit">px</span>
              </span>
            </label>
          </div>

          <div v-else-if="kind === 'html'" class="section">
            <div class="row" :class="{ disabled: !canSeparate }">
              <span class="label">{{ t("detail.exportSeparate") }}</span>
              <button
                class="switch"
                :class="{ on: separate && canSeparate }"
                type="button"
                role="switch"
                :aria-checked="separate && canSeparate"
                :disabled="!canSeparate"
                @click="toggleSeparate"
              >
                <span class="knob" />
              </button>
            </div>
            <p class="hint">
              {{
                separate && canSeparate
                  ? t("detail.exportZipHint", {
                      size: formatBytes(resourceSize),
                    })
                  : t("detail.exportSingleHint", {
                      size: formatBytes(singleSize),
                    })
              }}
            </p>
          </div>

          <div class="actions" :class="{ stacked: mobile }">
            <template v-if="mobile">
              <button class="button solid" type="button" @click="submit('file')">
                {{ t("detail.exportToFile") }}
              </button>
              <button
                v-if="kind === 'image'"
                class="button"
                type="button"
                @click="submit('gallery')"
              >
                {{ t("detail.exportGallery") }}
              </button>
              <button class="button" type="button" @click="submit('share')">
                {{ t("detail.exportShare") }}
              </button>
              <button class="button quiet" type="button" @click="emit('cancel')">
                {{ t("common.cancel") }}
              </button>
            </template>
            <template v-else>
              <button class="button" type="button" @click="emit('cancel')">
                {{ t("common.cancel") }}
              </button>
              <button class="button solid" type="button" @click="submit('file')">
                {{ t("detail.exportToFile") }}
              </button>
            </template>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.scrim {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--s-6);
  padding-inline: calc(var(--s-6) + var(--safe-left)) calc(var(--s-6) + var(--safe-right));
  padding-bottom: calc(var(--s-6) + var(--ime));
  background: var(--c-scrim);
}

.dialog {
  width: min(100%, 380px);
  max-height: 100%;
  overflow-y: auto;
  padding: var(--s-5);
  border-radius: var(--r-lg);
  background: var(--c-surface-1);
  border: 1px solid var(--c-hairline);
  box-shadow: var(--e-2);
  outline: none;
}

.title {
  font-size: var(--t-title);
  line-height: var(--t-title-lh);
  font-weight: 500;
  color: var(--c-on-surface);
}

.segmented {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 2px;
  margin-top: var(--s-4);
  padding: 2px;
  border-radius: var(--r-pill);
  background: var(--c-surface-2);
}

.segment {
  min-height: 34px;
  border-radius: var(--r-pill);
  color: var(--c-on-surface-muted);
  font-size: var(--t-small);
}

.segment.on {
  background: var(--c-surface-1);
  color: var(--c-on-surface);
  box-shadow: var(--e-1);
}

.section {
  margin-top: var(--s-4);
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s-3);
}

.row.disabled {
  opacity: 0.55;
}

.label {
  font-size: var(--t-small);
  line-height: var(--t-small-lh);
  color: var(--c-on-surface);
}

.number-wrap {
  display: inline-flex;
  align-items: center;
  gap: var(--s-1);
}

.number {
  width: 96px;
  height: 38px;
  padding-inline: var(--s-2);
  border: 1px solid var(--c-hairline);
  border-radius: var(--r-sm);
  background: var(--c-surface-2);
  color: var(--c-on-surface);
  font-size: var(--t-small);
  text-align: end;
  font-variant-numeric: tabular-nums;
}

.number:focus-visible {
  border-color: var(--c-primary);
  outline: none;
}

.unit {
  color: var(--c-on-surface-muted);
  font-size: var(--t-caption);
}

.hint {
  margin-top: var(--s-2);
  font-size: var(--t-caption);
  line-height: var(--t-caption-lh);
  color: var(--c-on-surface-muted);
}

.switch {
  position: relative;
  width: 44px;
  height: 26px;
  border-radius: var(--r-pill);
  background: var(--c-surface-2);
  border: 1px solid var(--c-hairline);
  flex: none;
}

.switch.on {
  background: var(--c-primary);
  border-color: var(--c-primary);
}

.switch:disabled {
  opacity: 0.45;
  cursor: default;
}

.knob {
  position: absolute;
  inset-block-start: 2px;
  inset-inline-start: 2px;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: var(--c-surface-1);
  transition: transform var(--m-1) var(--ease);
}

.switch.on .knob {
  transform: translateX(18px);
  background: var(--c-on-primary);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--s-2);
  margin-top: var(--s-5);
}

.actions.stacked {
  flex-direction: column;
}

.actions.stacked .button {
  width: 100%;
}

.button {
  min-height: 38px;
  padding-inline: var(--s-4);
  border-radius: var(--r-pill);
  font-size: var(--t-small);
  color: var(--c-on-surface-muted);
  background: var(--c-surface-2);
}

.button.solid {
  background: var(--c-primary);
  color: var(--c-on-primary);
}

.button.quiet {
  color: var(--c-on-surface-faint);
  background: transparent;
}

.dialog-enter-active,
.dialog-leave-active {
  transition: opacity var(--m-2) var(--ease);
}

.dialog-enter-active .dialog,
.dialog-leave-active .dialog {
  transition: transform var(--m-2) var(--ease);
}

.dialog-enter-from,
.dialog-leave-to {
  opacity: 0;
}

.dialog-enter-from .dialog,
.dialog-leave-to .dialog {
  transform: scale(0.96);
}
</style>
