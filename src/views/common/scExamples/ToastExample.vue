<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import { showToast, toastError, toastSuccess } from "@/composables/useToast";

const code = `<script setup>
import ScButton from "@/components/ScButton.vue";
import { showToast, toastSuccess, toastError } from "@/composables/useToast";
<\/script>

<template>
  <!-- ScToast 由布局挂载一次，页面只负责发消息 -->
  <ScButton @click="showToast('已开始同步')">普通提示</ScButton>
  <ScButton @click="toastSuccess('保存成功')">成功提示</ScButton>
  <ScButton @click="toastError('同步失败')">错误提示</ScButton>
</template>`;

const propsInfo = [
  { name: "<ScToast />", type: "component", default: "—", desc: "宿主组件，由 App.vue 与两端布局各挂载一次" },
  { name: "showToast", type: "function", default: "info", desc: "(message, type) 入队，type 为 info / success / error" },
  { name: "toastSuccess", type: "function", default: "—", desc: "成功态快捷入口" },
  { name: "toastError", type: "function", default: "—", desc: "错误态快捷入口" },
  { name: "dismissToast", type: "function", default: "—", desc: "(id) 立即移除；2.8 秒自动消失，最多同时 3 条" },
  { name: "usePageToast", type: "function", default: "—", desc: "把页面 error / notice 引用接入 Toast 并在展示后清空" },
];
</script>

<template>
  <ScExampleBlock
    title="ScToast"
    description="sc 体系轻提示宿主：读取 useToast 的只读状态，底部居中并避开底部导航与安全区，2.8 秒自动消失、最多同时 3 条、可点击 × 关闭。配色走 --sc-error/-success/-warning-* 语义令牌，桌面与移动共用；页面只需调用 showToast / toastSuccess / toastError，宿主由布局统一挂载。"
    :code="code"
    :props-info="propsInfo"
  >
    <div style="display: flex; flex-direction: column; gap: var(--sc-space-3); width: 100%">
      <div style="display: flex; flex-wrap: wrap; gap: var(--sc-space-2)">
        <ScButton @click="showToast('已开始同步')">普通提示</ScButton>
        <ScButton type="primary" @click="toastSuccess('保存成功')">成功提示</ScButton>
        <ScButton type="danger" @click="toastError('同步失败，请稍后重试')">错误提示</ScButton>
      </div>
      <p style="margin: 0; font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">
        提示在页面底部居中显示，2.8 秒后自动消失，也可点击右侧 × 手动关闭。
      </p>
    </div>
  </ScExampleBlock>
</template>
