<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";

const last = ref("");
const items = [
  { key: "sync", labelKey: "common.action.sync" },
  { key: "selectAll", labelKey: "common.action.selectAll" },
  { key: "exportFile", labelKey: "common.action.exportFile" },
  { key: "soon", labelKey: "common.action.import", disabled: true },
];

const code = `<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";

const items = [
  { key: "sync", labelKey: "common.action.sync" },
  { key: "selectAll", labelKey: "common.action.selectAll" },
  { key: "exportFile", labelKey: "common.action.exportFile" },
  { key: "soon", labelKey: "common.action.import", disabled: true },
];
<\/script>

<template>
  <!-- 不传 #trigger：内置 more 图标触发，align=end 贴右（主色底 appbar 场景） -->
  <ScPopupMenu :items="items" align="end" platform="mobile" @select="onSelect" />

  <!-- 传 #trigger：自定义按钮，v-bind="bind" 补齐 ARIA 与开关 -->
  <ScPopupMenu :items="items" @select="onSelect">
    <template #trigger="{ bind }">
      <ScButton v-bind="bind">
        {{ $t("common.action.export") }}<span class="sc-popup-menu__caret" />
      </ScButton>
    </template>
  </ScPopupMenu>
</template>`;

const propsInfo = [
  { name: "items", type: "Array", default: "[]", desc: "[{ key, labelKey | label, icon?, disabled?, divider?, danger?, selected? }]，labelKey 走 $t；icon 可选，当前弹出菜单统一纯文字" },
  { name: "align", type: "start | end", default: '"start"', desc: "弹出层左 / 右贴边；appbar 右侧菜单传 end" },
  { name: "ariaLabel", type: "string", default: '""', desc: "内置触发按钮的无障碍名称，默认 $t('common.field.actions')" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用触发按钮，同时透传给 #trigger 的 bind" },
  { name: "platform", type: '"" | "desktop" | "mobile"', default: '""', desc: "强制内置触发按钮平台外观，留空按 isMobile() 自动判定" },
  { name: "#trigger", type: "slot", default: "内置 more 图标", desc: "作用域 { open, toggle, bind }，bind 含 aria-haspopup / aria-expanded / disabled / onClick" },
  { name: "select", type: "event", default: "—", desc: "选中菜单项时触发，参数为 item.key" },
  { name: "关闭", type: "—", default: "—", desc: "系统返回键（useBackHandler）、外部点击、Escape 均由组件内收起" },
  { name: "层级", type: "—", default: "—", desc: "弹出层 z-index 95：高于 ScFullscreenDialog 50、低于 ScDialog 100" },
];
</script>

<template>
  <ScExampleBlock title="ScPopupMenu" description="sc 体系锚定弹出菜单（对齐 Android PopupMenu），统一移动 appbar「更多」溢出菜单与桌面工具栏下拉菜单。触发形态由页面指定：不传 #trigger 时用内置 more 图标按钮，传 #trigger 时用自定义按钮（v-bind=&quot;bind&quot; 补齐 ARIA 与开关）。组件只管开关、选中与关闭语义，业务动作走 @select；返回键、外部点击、Escape 与全应用互斥内聚，样式全走 sc 令牌。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 16px; width: 100%; max-width: 420px">
      <div style="display: inline-flex; align-items: center; gap: 12px; padding: 4px 8px; border-radius: var(--sc-radius-md); background: var(--sc-primary)">
        <span style="color: var(--sc-on-primary); font-size: var(--sc-font-lg)">应用标题</span>
        <ScPopupMenu :items="items" align="end" platform="mobile" @select="last = $event" />
      </div>
      <div style="display: flex; gap: 12px; align-items: flex-start">
        <ScPopupMenu :items="items" @select="last = $event">
          <template #trigger="{ bind }">
            <ScButton v-bind="bind">{{ $t("common.action.export") }}<span class="sc-popup-menu__caret" /></ScButton>
          </template>
        </ScPopupMenu>
      </div>
    </div>
    <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
      最近选中：{{ last || "—" }}（点击外部或按 Escape 可收起）
    </p>
  </ScExampleBlock>
</template>
