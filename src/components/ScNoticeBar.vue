<!--
 * ScNoticeBar —— 全局持续状态通知条（常驻、参与布局）。
 *
 * 由 MobileLayout 在 ScAppBar 正下方渲染一次；页面完全不感知。
 * 与 ScToast 分工：本组件是「状态横幅」（离线、同步暂停等），ScToast 是瞬时浮层。
 * 沉浸式页面由宿主按 chrome 隐藏，不需要各页单独处理。
 -->
<script setup>
import { dismissNotice } from "@/composables/useGlobalNotices";

defineProps({
  /** [{ id, level?, messageKey | message, actionLabelKey?, onAction?, dismissible? }] */
  items: { type: Array, default: () => [] },
});
</script>

<template>
  <div v-if="items.length" class="sc-notice-bar" role="status" aria-live="polite">
    <div
      v-for="item in items"
      :key="item.id"
      class="sc-notice-bar__item"
      :class="`sc-notice-bar__item--${item.level || 'warning'}`"
    >
      <span class="sc-notice-bar__dot" aria-hidden="true" />
      <span class="sc-notice-bar__text">
        {{ item.messageKey ? $t(item.messageKey) : item.message }}
      </span>
      <button
        v-if="item.actionLabelKey"
        type="button"
        class="sc-notice-bar__action"
        @click="item.onAction?.()"
      >
        {{ $t(item.actionLabelKey) }}
      </button>
      <button
        v-if="item.dismissible"
        type="button"
        class="sc-notice-bar__close"
        :aria-label="$t('common.action.close')"
        @click="dismissNotice(item.id)"
      >
        ×
      </button>
    </div>
  </div>
</template>

<style scoped>
.sc-notice-bar {
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--sc-warning-soft);
  border-bottom: 1px solid var(--sc-warning-border);
  color: var(--sc-warning);
}

.sc-notice-bar__item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 14px;
  font-size: 12px;
  line-height: 1.4;
}

.sc-notice-bar__item + .sc-notice-bar__item {
  border-top: 1px solid var(--sc-warning-border);
}

.sc-notice-bar__dot {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.sc-notice-bar__text {
  flex: 1;
  min-width: 0;
}

.sc-notice-bar__action,
.sc-notice-bar__close {
  flex: none;
  padding: 0 4px;
  border: 0;
  background: transparent;
  color: inherit;
  font-size: 12px;
}

.sc-notice-bar__close {
  font-size: 16px;
  line-height: 1;
}
</style>
