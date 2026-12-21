<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScChoiceDialog from "@/components/ScChoiceDialog.vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";

const open = ref(false);
const value = ref("system");
const last = ref("");
const items = [
  { key: "system", labelKey: "settings.language.followSystem" },
  { key: "light", labelKey: "settings.appearance.themeLight" },
  { key: "dark", labelKey: "settings.appearance.themeDark" },
  { key: "custom", label: "自定义（直接文案）" },
  { key: "soon", labelKey: "common.action.import", disabled: true },
];

// 页面掌控值与显隐：真实场景这里是写配置成功后再关窗，失败要回滚 + 报错。
function onSelect(key) {
  last.value = key;
  value.value = key;
  open.value = false;
}

const code = `<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScChoiceDialog from "@/components/ScChoiceDialog.vue";

const open = ref(false);
const value = ref("system");
const items = [
  { key: "system", labelKey: "settings.language.followSystem" },
  { key: "light", labelKey: "settings.appearance.themeLight" },
  { key: "dark", labelKey: "settings.appearance.themeDark" },
  { key: "custom", label: "自定义（直接文案）" },
  { key: "soon", labelKey: "common.action.import", disabled: true },
];

// 组件只发 select，不改值、不自动关窗
async function onSelect(key) {
  await updateConfig({ ui: { theme: key } });
  value.value = key;
  open.value = false;
}
<\/script>

<template>
  <ScButton type="primary" @click="open = true">打开选择弹层</ScButton>
  <ScChoiceDialog
    v-model:open="open"
    :title="$t('settings.appearance.mode')"
    :items="items"
    :value="value"
    @select="onSelect"
  />
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel），关闭语义由内层 ScDialog 提供" },
  { name: "title", type: "string", default: '""', desc: "对话框标题，同时作为 radiogroup 默认无障碍名称" },
  { name: "items", type: "Array", default: "[]", desc: "[{ key, labelKey | label, disabled? }]，labelKey 走 $t；与 ScSegmented / ScTabs / ScPopupMenu 同构" },
  { name: "value", type: "string | number", default: "null", desc: "当前选中项 key，只读展示（选中项显示 check 图标）；组件不提供 v-model" },
  { name: "ariaLabel", type: "string", default: '""', desc: "radiogroup 无障碍名称，默认取 title" },
  { name: "#actions", type: "slot", default: "内置取消按钮", desc: "底部操作区，默认 $t('common.action.cancel') 并触发关闭" },
  { name: "@select", type: "event", default: "—", desc: "点击 / 键盘选中项时触发，参数为 item.key；点击当前项同样触发" },
  { name: "@close", type: "event", default: "—", desc: "请求关闭时触发（遮罩 / 取消 / 返回键），v-model:open 已同步置 false" },
  { name: "键盘", type: "—", default: "—", desc: "role=radiogroup/radio + aria-checked，←/→/Home/End 移动焦点并选中，跳过禁用项" },
];
</script>

<template>
  <ScExampleBlock
    title="ScChoiceDialog"
    description="sc 体系单选弹层（对齐 Android AlertDialog.setSingleChoiceItems / Material simple dialog），用于「模态 + 标题 + 显示当前值 + 点击即选」的值选择。与 ScSegmented（内联胶囊）、ScPopupMenu（锚定动作菜单、不显示当前值、选中即收起）分工明确。组件只管显示选项、标出当前值与发 select 事件，不改值、不自动关窗：选择常带异步副作用（写配置 / 失败回滚 / 成功才关窗），值与显隐由页面掌控，因此没有 v-model，也不做相等守卫。关闭语义全部交给内层 ScDialog。"
    :code="code"
    :props-info="propsInfo"
  >
    <div style="display: flex; flex-direction: column; gap: 12px; align-items: flex-start">
      <ScButton type="primary" @click="open = true">打开选择弹层</ScButton>
      <p style="margin: 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前值：{{ value }}；最近选中：{{ last || "—" }}
      </p>
    </div>
    <ScChoiceDialog
      v-model:open="open"
      :title="$t('settings.appearance.mode')"
      :items="items"
      :value="value"
      @select="onSelect"
    />
  </ScExampleBlock>
</template>
