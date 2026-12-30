<!--
 * ScActionSheet —— sc 体系底部操作表（移动端二选一/多选一动作）。
 * 只负责「底部弹出 + 选项列表 + 关闭语义」，具体业务动作交给页面；
 * 遮罩、返回键（useBackHandler）与 v-model:open 与 ScDialog 保持一致。
 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  title: { type: String, default: "" },
  subtitle: { type: String, default: "" },
  items: { type: Array, default: () => [] },
  busy: { type: Boolean, default: false },
  busyText: { type: String, default: "" },
});

const emit = defineEmits(["select", "close"]);

function requestClose() {
  if (props.busy) return;
  open.value = false;
  emit("close");
}

function choose(item) {
  if (props.busy || item.disabled) return;
  emit("select", item.key);
}

useBackHandler(() => open.value, requestClose);
</script>

<template>
  <div v-if="open" class="sc-sheet__mask sc-fill" @click.self="requestClose">
    <div class="sc-sheet" role="dialog" :aria-modal="'true'" :aria-label="title || undefined">
      <header v-if="title || subtitle" class="sc-sheet__head">
        <h3 v-if="title" class="sc-sheet__title" :title="title">{{ title }}</h3>
        <p v-if="subtitle" class="sc-sheet__subtitle" :title="subtitle">{{ subtitle }}</p>
        <p v-if="busy && busyText" class="sc-sheet__busy">{{ busyText }}</p>
      </header>
      <div class="sc-sheet__list">
        <button
          v-for="item in items"
          :key="item.key"
          type="button"
          class="sc-sheet__item"
          :disabled="busy || item.disabled"
          @click="choose(item)"
        >
          <ScIcon v-if="item.icon" :name="item.icon" class="sc-sheet__icon" />
          <span class="sc-sheet__text">
            <span class="sc-sheet__label">{{ item.labelKey ? $t(item.labelKey) : item.label }}</span>
            <span v-if="item.hintKey || item.hint" class="sc-sheet__hint">
              {{ item.hintKey ? $t(item.hintKey) : item.hint }}
            </span>
          </span>
        </button>
      </div>
      <button type="button" class="sc-sheet__cancel" :disabled="busy" @click="requestClose">
        {{ $t("common.action.cancel") }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.sc-sheet__mask {
  z-index: 100;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  background: var(--sc-overlay);
}

.sc-sheet {
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 520px;
  max-height: 80vh;
  max-height: 80dvh;
  /* @compat[android-insets] 用 --inset-bottom 兼顾 env() 与原生注入的 --safe-bottom */
  padding: 16px 16px calc(12px + var(--inset-bottom, 0px));
  border-radius: var(--sc-radius-lg) var(--sc-radius-lg) 0 0;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  box-shadow: var(--sc-shadow-lg);
}

.sc-sheet__head {
  flex: none;
  padding: 0 var(--sc-space-2) var(--sc-space-3);
}

.sc-sheet__title {
  margin: 0;
  font-size: var(--sc-font-lg);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-sheet__subtitle {
  margin: 4px 0 0;
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface-variant);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-sheet__busy {
  margin: 6px 0 0;
  font-size: var(--sc-font-sm);
  color: var(--sc-primary);
}

.sc-sheet__list {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: var(--sc-space-1);
  min-height: 0;
  padding: var(--sc-space-1) 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  -webkit-overflow-scrolling: touch;
  border-top: 1px solid var(--sc-outline);
  border-bottom: 1px solid var(--sc-outline);
}

.sc-sheet__item {
  display: flex;
  align-items: center;
  gap: var(--sc-space-3);
  width: 100%;
  min-height: 56px;
  padding: 8px var(--sc-space-2);
  border: 0;
  border-radius: var(--sc-radius-md);
  background: transparent;
  color: var(--sc-on-surface);
  text-align: left;
  cursor: pointer;
}

.sc-sheet__item:hover:not(:disabled) {
  background: var(--sc-hover);
}

.sc-sheet__item:active:not(:disabled) {
  background: var(--sc-primary-soft);
}

.sc-sheet__item:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}

.sc-sheet__icon {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--sc-primary);
}

.sc-sheet__text {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.sc-sheet__label {
  font-size: var(--sc-font-md);
  font-weight: 500;
}

.sc-sheet__hint {
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface-variant);
  line-height: 1.4;
}

.sc-sheet__cancel {
  flex: none;
  width: 100%;
  min-height: 44px;
  margin-top: var(--sc-space-2);
  border: 0;
  border-radius: var(--sc-radius-md);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-size: var(--sc-font-md);
  font-weight: 600;
  cursor: pointer;
}

.sc-sheet__cancel:disabled {
  opacity: var(--sc-disabled-opacity);
  cursor: not-allowed;
}
</style>
