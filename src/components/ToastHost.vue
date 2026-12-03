<!-- 移动端 Toast 宿主：底部居中、避开底部导航与安全区，可点击关闭。 -->
<script setup>
import { dismissToast, toasts } from "@/composables/useToast";
</script>

<template>
  <div class="toast-host" aria-live="polite">
    <TransitionGroup name="toast">
      <div
        v-for="item in toasts.items"
        :key="item.id"
        class="toast"
        :class="item.type"
        role="status"
      >
        <span class="toast-text">{{ item.message }}</span>
        <button
          type="button"
          class="toast-close"
          :aria-label="$t('common.close')"
          @click="dismissToast(item.id)"
        >
          ×
        </button>
      </div>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.toast-host {
  position: fixed;
  bottom: calc(56px + var(--inset-bottom) + 12px);
  right: 0;
  left: 0;
  z-index: 1200;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 0 16px;
  pointer-events: none;
}

.toast {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  width: 100%;
  max-width: 420px;
  padding: 10px 12px;
  border: 1px solid var(--notice-border);
  border-left-width: 4px;
  border-radius: 8px;
  box-shadow: 0 8px 24px rgb(0 0 0 / 18%);
  font-size: 13px;
  line-height: 1.45;
  pointer-events: auto;
}

.toast.error {
  border-color: var(--danger-border);
  border-left-color: var(--danger);
  background: var(--danger-soft);
  color: var(--danger);
}

.toast.success {
  border-color: var(--success-border);
  border-left-color: var(--success);
  background: var(--success-soft);
  color: var(--success);
}

.toast.info {
  border-left-color: var(--notice-text);
  background: var(--notice-bg);
  color: var(--notice-text);
}

.toast-text {
  flex: 1;
  min-width: 0;
  word-break: break-word;
}

.toast-close {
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

.toast-close:active {
  opacity: 1;
}

.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.18s ease, transform 0.18s ease;
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
