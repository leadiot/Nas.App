<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScCheckbox from "@/components/ScCheckbox.vue";

const checked = ref(true);
const partial = ref(true);

const code = `<script setup>
import { ref } from "vue";
import ScCheckbox from "@/components/ScCheckbox.vue";

const checked = ref(true);
<\/script>

<template>
  <!-- v-model 绑定 Boolean；aria-label 走 $attrs 透传到隐藏原生 input -->
  <ScCheckbox v-model="checked" aria-label="全选" />

  <!-- 受控用法：:checked + @change（ScTable 与移动端列表采用） -->
  <ScCheckbox :checked="checked" @change="checked = $event" />

  <!-- 半选态（indeterminate_check_box_outline） -->
  <ScCheckbox :checked="false" indeterminate aria-label="部分选中" />

  <!-- 禁用态 -->
  <ScCheckbox :checked="true" disabled aria-label="禁用" />
</template>`;

const propsInfo = [
  { name: "modelValue", type: "boolean", default: "false", desc: "选中状态（v-model）" },
  { name: "checked", type: "boolean", default: "false", desc: "受控选中状态，配合 @change 使用" },
  { name: "indeterminate", type: "boolean", default: "false", desc: "半选态，显示 indeterminate_check_box_outline 且 aria-checked=mixed" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用态，同时作用于原生 input" },
  { name: "size", type: "number | string", default: "20", desc: "图标显示尺寸（px 或 CSS 长度）" },
  { name: "$attrs", type: "—", default: "—", desc: "aria-label / @click.stop 等透传到隐藏的原生 input" },
  { name: "change", type: "event", default: "—", desc: "状态变化时触发，参数为新状态 Boolean" },
];
</script>

<template>
  <ScExampleBlock title="ScCheckbox" description="sc 体系复选框，统一全应用列表多选的选择图标：未选 check_box_outline_blank、已选 check_box、半选 indeterminate_check_box_outline。隐藏的原生 input[type=checkbox] 覆盖组件区域，保留键盘聚焦与无障碍语义；颜色走 --sc-primary / --sc-on-surface-hint，尺寸默认 20px。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 14px; width: 100%; max-width: 320px">
      <div style="display: flex; align-items: center; gap: 10px">
        <ScCheckbox v-model="checked" aria-label="选中示例" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">
          v-model：{{ checked ? "已选" : "未选" }}
        </span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px">
        <ScCheckbox :checked="false" indeterminate aria-label="半选示例" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">半选态</span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px">
        <ScCheckbox :checked="partial" @change="partial = $event" aria-label="受控示例" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">
          受控 :checked + @change：{{ partial ? "已选" : "未选" }}
        </span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px">
        <ScCheckbox :checked="true" disabled aria-label="禁用示例" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface-variant)">禁用态</span>
      </div>
    </div>
  </ScExampleBlock>
</template>
