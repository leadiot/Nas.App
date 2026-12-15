<!--
 * ScFullscreenDialog —— 移动端全屏「Activity 风格」对话框（平台专属）。
 * 与 ScDialog 的遮罩卡片并列：内容较多、需要完整窗口与返回按钮的交互用它。
 * 只做窗口骨架：fixed 全屏 + 品牌色 appbar（返回 / 标题 / #actions）+ 滚动 body + #footer，
 * 业务内容与表单留在页面。不接管 mobileNav / Activity 栈，显隐由 v-model:open
 * （或页面 v-if 分支 + :open="true"）控制。
 * 返回箭头与系统返回键统一走 useBackHandler，保证「最上层窗口先关闭」；
 * back 传函数时交给页面拦截（如编辑器的未保存确认）。
 * 后续收敛非 ScDialog 手写弹层时，内容较多的 .ap-dialog 表单 / 选择器应迁到本组件。
-->
<script setup>
import { computed } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  /** appbar 标题；也可用 #title 槽覆盖。 */
  title: { type: String, default: "" },
  /** 返回按钮：false 隐藏；函数为自定义返回拦截；不传或 true 时显示并自动关闭。
   *  default: undefined 保证未传时不会被布尔转换 cast 成 false。 */
  back: { type: [Boolean, Function], default: undefined },
  /** 透传到滚动内容区，供页面保留自己的命名空间类与 scoped 覆盖。 */
  bodyClass: { type: [String, Object, Array], default: "" },
});

const emit = defineEmits(["close", "back"]);

const showBack = computed(() => props.back !== false);

function requestClose() {
  open.value = false;
  emit("close");
}

function onBack() {
  // 与 ScPage.onBack 一致：函数型 back 是页面契约，完全交由页面处理。
  if (typeof props.back === "function") {
    props.back();
    return;
  }
  emit("back");
  requestClose();
}

// 打开时接管系统返回键；KeepAlive 失活 / 卸载由 useBackHandler 自动移除。
useBackHandler(() => open.value, onBack);
</script>

<template>
  <div v-if="open" class="sc-fullscreen-dialog">
    <header class="sc-fullscreen-dialog__appbar">
      <button
        v-if="showBack"
        type="button"
        class="sc-fullscreen-dialog__back"
        :aria-label="$t('common.back')"
        @click="onBack"
      >
        <ScIcon name="arrow-back" />
      </button>
      <span class="sc-fullscreen-dialog__title"><slot name="title">{{ title }}</slot></span>
      <div class="sc-fullscreen-dialog__actions"><slot name="actions" /></div>
    </header>

    <div class="sc-fullscreen-dialog__body" :class="bodyClass"><slot /></div>

    <footer v-if="$slots.footer" class="sc-fullscreen-dialog__footer"><slot name="footer" /></footer>
  </div>
</template>

<style scoped>
/* z-index 与迁移前全屏子视图一致（50），低于 .ap-dialog-mask（90），
   使「编辑器未保存 → 弹确认框」等弹层仍能叠在全屏窗口之上。 */
.sc-fullscreen-dialog {
  position: fixed;
  z-index: 50;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--sc-background);
}

/* 品牌底的前景必须与 brand 配对，沿用 ScPage 修过的 --sc-on-secondary。 */
.sc-fullscreen-dialog__appbar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) var(--sc-space-2) 0;
  background: var(--sc-secondary);
  color: var(--sc-on-secondary);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.16);
}

.sc-fullscreen-dialog__back {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: inherit;
}

.sc-fullscreen-dialog__back svg {
  width: 22px;
  height: 22px;
}

.sc-fullscreen-dialog__back:active {
  background: rgba(255, 255, 255, 0.16);
}

.sc-fullscreen-dialog__title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 16px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sc-fullscreen-dialog__actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
}

/* 槽内容编译在页面作用域，这里只补齐工具按钮的圆形外观与前景继承。 */
.sc-fullscreen-dialog__actions > :deep(button) {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 40px;
  height: 40px;
  padding: 0 8px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: inherit;
}

.sc-fullscreen-dialog__actions > :deep(button):active {
  background: rgba(255, 255, 255, 0.16);
}

.sc-fullscreen-dialog__actions :deep(svg) {
  width: 22px;
  height: 22px;
}

.sc-fullscreen-dialog__body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
  padding: var(--sc-space-3);
}

.sc-fullscreen-dialog__footer {
  flex: none;
}
</style>
