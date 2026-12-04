<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { t } from "../i18n";
import { useBackLayer } from "../composables/useBackLayer";

const props = defineProps<{ open: boolean }>();

const emit = defineEmits<{
  file: [];
  gallery: [];
  photo: [];
  video: [];
  cancel: [];
}>();

useBackLayer(
  () => props.open,
  () => emit("cancel"),
);

const dialog = ref<HTMLElement | null>(null);

watch(
  () => props.open,
  async (open) => {
    if (!open) return;
    await nextTick();
    dialog.value?.focus();
  },
);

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
          :aria-label="t('editor.pickMedia')"
        >
          <h2 class="title">{{ t("editor.pickMedia") }}</h2>
          <div class="options">
            <button class="option" type="button" @click="emit('file')">
              {{ t("editor.pickFromFiles") }}
            </button>
            <button class="option" type="button" @click="emit('gallery')">
              {{ t("editor.pickFromGallery") }}
            </button>
            <div class="pair">
              <button class="option" type="button" @click="emit('photo')">
                {{ t("editor.takePhoto") }}
              </button>
              <button class="option" type="button" @click="emit('video')">
                {{ t("editor.takeVideo") }}
              </button>
            </div>
          </div>
          <button class="cancel" type="button" @click="emit('cancel')">
            {{ t("common.cancel") }}
          </button>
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
  width: min(100%, 360px);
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

.options {
  display: flex;
  flex-direction: column;
  gap: var(--s-2);
  margin-top: var(--s-4);
}

.pair {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--s-2);
}

.pair .option {
  text-align: center;
}

.option {
  min-height: 44px;
  padding-inline: var(--s-4);
  border-radius: var(--r-md);
  background: var(--c-surface-2);
  color: var(--c-on-surface);
  font-size: var(--t-small);
  text-align: start;
}

@media (hover: hover) {
  .option:hover {
    background: var(--c-primary-soft);
  }
}

.cancel {
  width: 100%;
  min-height: 40px;
  margin-top: var(--s-3);
  border-radius: var(--r-pill);
  color: var(--c-on-surface-faint);
  font-size: var(--t-small);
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
