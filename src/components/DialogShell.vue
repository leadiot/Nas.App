<!--
 * 通用对话框外壳：遮罩 + .dialog 卡片 + 标题 + 内容插槽 + 底部按钮插槽。
 * 只负责结构与关闭语义（点遮罩 / 返回键 / v-model），业务内容由调用方通过插槽提供，
 * 便于把各页重复的「dialog-mask > .dialog > 标题 + actions」结构收敛到一处。
-->
<script setup>
import { useBackHandler } from "@/composables/useBackHandler";

const open = defineModel("open", { type: Boolean, default: false });

defineProps({
  title: { type: String, default: "" },
});

const emit = defineEmits(["close"]);

function requestClose() {
  open.value = false;
  emit("close");
}

// 打开时接管系统返回键，关闭自己；页面无需再单独为这个弹层注册
useBackHandler(() => open.value, requestClose);
</script>

<template>
  <div v-if="open" class="dialog-mask" @click.self="requestClose">
    <div class="dialog dialog-shell" role="dialog" :aria-label="title">
      <h3 class="dialog-title">{{ title }}</h3>
      <slot />
      <div class="dialog-actions">
        <slot name="actions" />
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 让内容纵向堆叠并限制高度（列表可滚动），复用全局 .dialog 的宽度、内边距与背景 */
.dialog-shell {
  display: flex;
  flex-direction: column;
  gap: 12px;
  max-height: 76vh;
}
</style>
