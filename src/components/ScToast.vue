<!--
 * ScToast —— sc 体系轻提示宿主：读取 useToast 的只读状态，底部居中、避开底部导航与安全区，
 * 可点击关闭。由 App.vue（绑定页）与两端布局各挂载一次，桌面 / 移动共用。
-->
<script setup>
import { dismissToast, toasts } from "@/composables/useToast";
</script>

<template>
  <div class="sc-toast" aria-live="polite">
    <TransitionGroup name="sc-toast">
      <div
        v-for="item in toasts.items"
        :key="item.id"
        class="sc-toast__item"
        :class="`sc-toast__item--${item.type}`"
        role="status"
      >
        <span class="sc-toast__text">{{ item.message }}</span>
        <button
          type="button"
          class="sc-toast__close"
          :aria-label="$t('common.action.close')"
          @click="dismissToast(item.id)"
        >
          ×
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.sc-toast {
  position: fixed;
  bottom: calc(56px + var(--inset-bottom) + 12px);
  right: 0;
  left: 0;
  z-index: 1200;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--sc-space-2);
  padding: 0 var(--sc-space-4);
  pointer-events: none;
}

.sc-toast__item {
  display: flex;
  align-items: flex-start;
  gap: var(--sc-space-2);
  width: 100%;
  max-width: 420px;
  padding: 10px var(--sc-space-3);
  border: 1px solid var(--sc-warning-border);
  border-left-width: 4px;
  border-radius: var(--sc-radius-md);
  box-shadow: 0 8px 24px rgb(0 0 0 / 18%);
  font-size: var(--sc-font-sm);
  line-height: 1.45;
  pointer-events: auto;
}

.sc-toast__item--error {
  border-color: var(--sc-error-border);
  border-left-color: var(--sc-error);
  background: var(--sc-error-soft);
  color: var(--sc-error);
}

.sc-toast__item--success {
  border-color: var(--sc-success-border);
  border-left-color: var(--sc-success);
  background: var(--sc-success-soft);
  color: var(--sc-success);
}

.sc-toast__item--info {
  border-left-color: var(--sc-warning);
  background: var(--sc-warning-soft);
  color: var(--sc-warning);
}

.sc-toast__text {
  flex: 1;
  min-width: 0;
  word-break: break-word;
}

.sc-toast__close {
  flex: none;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  font-size: 18px;
  line-height: 20px;
  opacity: 0.7;
}

.sc-toast__close:active {
  opacity: 1;
}

.sc-toast-enter-active,
.sc-toast-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.sc-toast-enter-from,
.sc-toast-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
