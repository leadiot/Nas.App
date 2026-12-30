<!--
 * ScSwipeHint —— 移动端左滑手势一次性引导条。
 * 由 MobileLayout 挂一次，ScSwipeRow 首次出现时经 useSwipeHint 触发；
 * 点击「知道了」或用户自行完成一次左滑后收起，不常驻占行宽。
 -->
<script setup>
import ScIcon from "@/components/ScIcon.vue";
import { dismissSwipeHint, swipeHintVisible } from "@/composables/useSwipeHint";
</script>

<template>
  <Teleport to="body">
    <div v-if="swipeHintVisible" class="sc-swipe-hint" data-platform="mobile" role="status">
      <ScIcon name="swipe_left" class="sc-swipe-hint__icon" />
      <span class="sc-swipe-hint__text">{{ $t("common.hint.swipeActions") }}</span>
      <button type="button" class="sc-swipe-hint__btn" @click="dismissSwipeHint">
        {{ $t("common.action.gotIt") }}
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
.sc-swipe-hint {
  position: fixed;
  z-index: 90;
  left: 50%;
  /* @compat[android-insets] 贴边浮层统一用 --inset-bottom（Teleport to body 不影响 :deep()） */
  bottom: calc(20px + var(--inset-bottom, 0px));
  display: flex;
  align-items: center;
  gap: 10px;
  width: max-content;
  max-width: calc(100vw - 32px);
  padding: 10px 14px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-lg);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  box-shadow: var(--sc-shadow-lg);
  transform: translateX(-50%);
  animation: sc-swipe-hint-in 0.2s ease;
}

.sc-swipe-hint__icon {
  flex: none;
  width: 20px;
  height: 20px;
  color: var(--sc-primary);
}

.sc-swipe-hint__text {
  flex: 1;
  min-width: 0;
  font-size: var(--sc-font-sm);
  line-height: 1.4;
}

.sc-swipe-hint__btn {
  flex: none;
  padding: 4px 6px;
  border: 0;
  border-radius: var(--sc-radius-sm);
  background: transparent;
  color: var(--sc-primary);
  font-size: var(--sc-font-sm);
  font-weight: 600;
  cursor: pointer;
}

.sc-swipe-hint__btn:hover {
  background: var(--sc-primary-soft);
}

@keyframes sc-swipe-hint-in {
  from {
    opacity: 0;
    transform: translate(-50%, 8px);
  }
  to {
    opacity: 1;
    transform: translate(-50%, 0);
  }
}
</style>
