<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";

const open = ref(false);
const saved = ref(false);

const code = `<script setup>
import { ref } from "vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";

const open = ref(false);
<\/script>

<template>
  <ScButton type="primary" @click="open = true">打开全屏窗口</ScButton>

  <!-- 内容较多的交互用全屏窗口；返回箭头与系统返回键都走 useBackHandler -->
  <ScFullscreenDialog v-model:open="open" title="编辑资料" body-class="editor-body">
    <template #actions>
      <button type="button" @click="open = false"><ScIcon name="check" /></button>
    </template>

    <p>这里是内容较多的表单 / 详情，滚动区由组件提供。</p>
    <template #footer>
      <div class="footer-bar">
        <ScButton @click="open = false">取消</ScButton>
        <ScButton type="primary" @click="open = false">保存</ScButton>
      </div>
    </template>
  </ScFullscreenDialog>
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel）；也可页面 v-if + :open=\"true\"" },
  { name: "title", type: "string", default: '""', desc: "appbar 标题，也可用 #title 槽覆盖" },
  { name: "back", type: "boolean | function", default: "undefined", desc: "false 隐藏返回按钮；函数则交给页面拦截（如未保存确认）" },
  { name: "bodyClass", type: "string | object | array", default: '""', desc: "透传到滚动内容区，供页面保留命名空间类与 scoped 覆盖" },
  { name: "default", type: "slot", default: "—", desc: "滚动内容区内容" },
  { name: "actions", type: "slot", default: "—", desc: "appbar 右侧工具按钮" },
  { name: "footer", type: "slot", default: "—", desc: "固定底栏" },
  { name: "@close", type: "event", default: "—", desc: "请求关闭时触发" },
  { name: "@back", type: "event", default: "—", desc: "点返回箭头且 back 非函数时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScFullscreenDialog"
    description="移动端全屏 Activity 风格窗口（平台专属）：内容较多、需要完整窗口与返回按钮的交互用它与 ScDialog 的遮罩卡片并列。组件只管窗口骨架，返回箭头与系统返回键统一走 useBackHandler。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScButton type="primary" @click="open = true">打开全屏窗口</ScButton>
    <p v-if="saved" style="margin-top: 8px; font-size: 12px">已保存（演示）</p>

    <ScFullscreenDialog v-model:open="open" title="编辑资料" body-class="fsd-demo-body">
      <template #actions>
        <button type="button" :aria-label="$t('common.action.save')" @click="saved = true; open = false">
          <ScIcon name="check" />
        </button>
      </template>

      <div class="fsd-demo-card">
        <h3>基本信息</h3>
        <p>这里是内容较多的表单 / 详情区域，滚动由组件的 body 提供，appbar 与底栏固定。</p>
        <p v-for="i in 8" :key="i">第 {{ i }} 段示例内容：用于演示长内容在窗口内滚动，返回箭头始终可见。</p>
      </div>

      <template #footer>
        <div class="fsd-demo-footer">
          <ScButton @click="open = false">取消</ScButton>
          <ScButton type="primary" @click="saved = true; open = false">保存</ScButton>
        </div>
      </template>
    </ScFullscreenDialog>
  </ScExampleBlock>
</template>

<style scoped>
:deep(.sc-fullscreen-dialog__body.fsd-demo-body) {
  padding: 16px;
}
.fsd-demo-card {
  padding: 16px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  color: var(--sc-on-surface);
}
.fsd-demo-card h3 {
  margin: 0 0 8px;
  font-size: var(--sc-font-lg);
}
.fsd-demo-card p {
  margin: 0 0 8px;
  font-size: var(--sc-font-sm);
  line-height: 1.6;
}
.fsd-demo-footer {
  display: flex;
  gap: 12px;
  padding: 12px 16px calc(12px + var(--inset-bottom));
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
}
.fsd-demo-footer > * {
  flex: 1;
}
</style>
