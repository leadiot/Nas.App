<script setup>
import { computed, ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScFab from "@/components/ScFab.vue";

const mode = ref("pure"); // pure | menu | dial | none
const lastSelected = ref("");

const menuItems = [
  { key: "scan", label: "扫码添加", icon: "scan" },
  { key: "manual", label: "手动输入", icon: "edit" },
  { key: "import", label: "导入文件", icon: "download", disabled: true },
];

const dialItems = [
  { key: "scan", label: "扫码添加", icon: "scan" },
  { key: "manual", label: "手动输入", icon: "edit" },
  { key: "music", label: "音乐", icon: "music" },
];

const showFab = computed(() => mode.value !== "none");
const hasMenu = computed(() => mode.value === "menu" || mode.value === "dial");

function onSelect(key) {
  lastSelected.value = key;
}

const code = `<script setup>
import ScIcon from "@/components/ScIcon.vue";
import ScFab from "@/components/ScFab.vue";

const items = [
  { key: "scan", label: "扫码添加", icon: "scan" },
  { key: "manual", label: "手动输入", icon: "edit" },
];
<\/script>

<template>
  <!-- 纯按钮：不传 items，图标走默认槽 -->
  <ScFab aria-label="新增" @click="create">
    <ScIcon name="plus" />
  </ScFab>

  <!-- 文字菜单：传 items，点击向上弹出 -->
  <ScFab :items="items" mode="menu" @select="onSelect">
    <ScIcon name="plus" />
  </ScFab>

  <!-- Speed Dial：mode="dial"，圆形子按钮 + 标签 -->
  <ScFab :items="items" mode="dial" @select="onSelect">
    <ScIcon name="plus" />
  </ScFab>
</template>`;

const propsInfo = [
  { name: "items", type: "array", default: "[]", desc: "菜单项 [{ key, labelKey | label, icon?, disabled? }]；为空即纯按钮" },
  { name: "mode", type: "string", default: '"menu"', desc: "弹出形态：menu 文字菜单 / dial 速度拨号" },
  { name: "default", type: "slot", default: "—", desc: "主按钮内容，通常放 <ScIcon />" },
  { name: "@select", type: "event", default: "—", desc: "选中菜单项时触发，回传 key" },
  { name: "aria-label", type: "attr", default: "—", desc: "无障碍标签，经 $attrs 透传（纯按钮 / 主按钮）" },
  { name: "@click", type: "event", default: "—", desc: "纯按钮模式下的点击事件，经 $attrs 透传" },
];
</script>

<template>
  <ScExampleBlock
    title="ScFab"
    description="悬浮操作按钮（对齐 Nas.Android FloatingActionButton）。不传 items 是纯按钮；传 items 后点击向上弹出，mode=menu 文字菜单 / mode=dial 速度拨号。显隐与触发交给页面，图标走默认槽。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="demo-controls">
      <ScButton size="small" :type="mode === 'pure' ? 'primary' : 'default'" @click="mode = 'pure'">
        纯按钮
      </ScButton>
      <ScButton size="small" :type="mode === 'menu' ? 'primary' : 'default'" @click="mode = 'menu'">
        文字菜单
      </ScButton>
      <ScButton size="small" :type="mode === 'dial' ? 'primary' : 'default'" @click="mode = 'dial'">
        速度拨号
      </ScButton>
      <ScButton size="small" @click="mode = 'none'">隐藏</ScButton>
    </div>

    <p class="demo-note">
      切换形态后点右下角 FAB 查看弹出效果（展开时主图标旋转为 ×；再次点击 / 点外部 / Escape / 返回键收起）。
    </p>
    <p v-if="lastSelected" class="demo-note">最近选择：{{ lastSelected }}</p>

    <ScFab v-if="showFab && !hasMenu" aria-label="新增" @click="lastSelected = 'click'">
      <ScIcon name="plus" />
    </ScFab>
    <ScFab v-else-if="showFab && mode === 'menu'" :items="menuItems" mode="menu" @select="onSelect">
      <ScIcon name="plus" />
    </ScFab>
    <ScFab v-else-if="showFab && mode === 'dial'" :items="dialItems" mode="dial" @select="onSelect">
      <ScIcon name="plus" />
    </ScFab>
  </ScExampleBlock>
</template>

<style scoped>
.demo-controls {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.demo-note {
  margin: 8px 0 0;
  font-size: 13px;
  color: var(--sc-on-surface-variant);
}
</style>
