<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScColorPicker from "@/components/ScColorPicker.vue";

const brand = ref("#2b6de5");
const ink = ref("#333333");
const highlight = ref("#fff59d");
const compact = ref("#e5534b");
const lastChange = ref("—");

const PRESETS = ["#2b6de5", "#34a853", "#fbbc04", "#ea4335", "#9334e6", "#00acc1", "#333333", "#ffffff"];

function onChange(value) {
  lastChange.value = value;
}

const code = `<script setup>
import { ref } from "vue";
import ScColorPicker from "@/components/ScColorPicker.vue";

const brand = ref("#2b6de5");
const ink = ref("#333333");
const compact = ref("#e5534b");
const PRESETS = ["#2b6de5", "#34a853", "#fbbc04", "#ea4335", "#9334e6"];
<\/script>

<template>
  <!-- 默认：取色块 + Hex 输入 + 预设色块，@change 在原生取色确认 / Hex 提交 / 点预设时触发 -->
  <ScColorPicker v-model="brand" :presets="PRESETS" @change="onChange" />

  <!-- 尺寸与 ScInput 对齐 -->
  <ScColorPicker v-model="brand" size="small" :presets="PRESETS" />
  <ScColorPicker v-model="brand" size="large" :presets="PRESETS" />

  <!-- 关闭 Hex 输入，仅保留取色块 -->
  <ScColorPicker v-model="ink" :show-hex="false" />

  <!-- 自定义 trigger：原生取色入口仍由组件叠加，外观自己决定 -->
  <ScColorPicker v-model="compact" :show-hex="false">
    <template #trigger="{ color }">
      <span class="my-swatch" :style="{ background: color }"></span>
    </template>
  </ScColorPicker>

  <!-- 禁用 -->
  <ScColorPicker :model-value="'#8a8a8a'" disabled :presets="PRESETS" />
</template>`;

const propsInfo = [
  { name: "v-model", type: "string", default: '"#000000"', desc: "当前颜色，固定小写 #rrggbb；3 位简写自动补全为 6 位" },
  { name: "showHex", type: "boolean", default: "true", desc: "显示右侧 Hex 输入框（6 位实时同步，失焦 / 回车提交，Esc 撤销）" },
  { name: "presets", type: "string[]", default: "[]", desc: "预设色块（#rrggbb），点击即选中并触发 change" },
  { name: "size", type: "default | large | small", default: "default", desc: "尺寸，与 ScInput 对齐（32 / 40 / 26px）" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用取色块、Hex 输入与预设色块" },
  { name: "aria-label", type: "string", default: '""', desc: "无障碍名称，同时作为取色块 title" },
  { name: "#trigger", type: "slot { color }", default: "—", desc: "自定义取色块内容（如富文本工具栏的 A / 色条），原生取色输入仍由组件叠加" },
  { name: "@change", type: "event (color)", default: "—", desc: "原生取色确认、Hex 提交、点击预设时触发，参数为规整后的 #rrggbb" },
];
</script>

<template>
  <ScExampleBlock
    title="ScColorPicker"
    description="sc 体系颜色选择器：透明原生 input[type=color] 叠加为取色块，点击直接唤起系统取色器并保留键盘与无障碍语义；旁配可编辑 Hex 输入与预设色块，v-model 始终为规整的小写 #rrggbb。外观用 --sc-color-picker-control / --sc-color-picker-preset 覆盖，全部颜色取自 sc-* 令牌，随主题与色板自适应。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="picker-column">
      <div class="picker-row">
        <span class="picker-caption">默认 · Hex + 预设多选（当前 {{ brand }}）</span>
        <ScColorPicker v-model="brand" :presets="PRESETS" aria-label="品牌色" @change="onChange" />
      </div>
      <div class="picker-row">
        <span class="picker-caption">尺寸：small / default / large</span>
        <div class="picker-line">
          <ScColorPicker v-model="brand" size="small" :presets="PRESETS" aria-label="小号" />
          <ScColorPicker v-model="brand" aria-label="默认" />
          <ScColorPicker v-model="brand" size="large" aria-label="大号" />
        </div>
      </div>
      <div class="picker-row">
        <span class="picker-caption">关闭 Hex 输入 · 仅取色块（当前 {{ ink }}）</span>
        <div class="picker-line">
          <ScColorPicker v-model="ink" :show-hex="false" aria-label="文字色" />
          <span class="picker-swatch-text">{{ ink }}</span>
        </div>
      </div>
      <div class="picker-row">
        <span class="picker-caption">自定义 trigger（当前 {{ compact }}）</span>
        <ScColorPicker v-model="compact" :show-hex="false" aria-label="填充色" @change="onChange">
          <template #trigger="{ color }">
            <span class="picker-fill" :style="{ background: color }"></span>
            <span>填充色</span>
          </template>
        </ScColorPicker>
      </div>
      <div class="picker-row">
        <span class="picker-caption">禁用</span>
        <ScColorPicker model-value="#8a8a8a" disabled :presets="PRESETS" aria-label="禁用示例" />
      </div>
      <div class="picker-row">
        <span class="picker-caption">最近一次 change：{{ lastChange }}</span>
      </div>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
/* 展示块是 flex-wrap；取色器用单列容器承载 */
.picker-column {
  display: grid;
  width: 100%;
  gap: var(--sc-space-4);
}

.picker-row {
  display: grid;
  gap: 8px;
}

.picker-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--sc-space-3);
}

.picker-caption {
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}

.picker-swatch-text {
  color: var(--sc-on-surface-variant);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: var(--sc-font-sm);
}

.picker-fill {
  display: inline-block;
  box-sizing: border-box;
  width: 20px;
  height: 20px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-xs);
}
</style>
