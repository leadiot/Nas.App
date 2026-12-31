<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScRadio from "@/components/ScRadio.vue";

const picked = ref("a");
const single = ref(true);

const code = `<script setup>
import { ref } from "vue";
import ScRadio from "@/components/ScRadio.vue";

const picked = ref("a");
const single = ref(true);
<\/script>

<template>
  <!-- 分组单选：同 name 互斥，v-model 绑定选中项的 value -->
  <ScRadio v-model="picked" name="demo-group" value="a">选项 A<\/ScRadio>
  <ScRadio v-model="picked" name="demo-group" value="b">选项 B<\/ScRadio>
  <ScRadio v-model="picked" name="demo-group" value="c" disabled>选项 C（禁用）<\/ScRadio>

  <!-- 受控布尔用法：:checked + @change，与 ScCheckbox 同口径 -->
  <ScRadio :checked="single" :size="16" @change="single = $event" aria-label="单项" />

  <!-- 纯图标用法（无插槽时 24x24 点击热区） -->
  <ScRadio v-model="picked" name="demo-icon" value="b" aria-label="仅单选图标" />
</template>`;

const propsInfo = [
  { name: "modelValue", type: "string | number | boolean", default: "null", desc: "v-model 绑定的当前值；非 Boolean 时按 value 相等判定选中" },
  { name: "checked", type: "boolean", default: "false", desc: "受控选中状态（未绑定 v-model 时生效）" },
  { name: "value", type: "string | number | boolean", default: '"on"', desc: "本选项的值，配合 v-model 与同 name 分组互斥使用" },
  { name: "disabled", type: "boolean", default: "false", desc: "禁用态，同时作用于原生 input" },
  { name: "size", type: "number | string", default: "20", desc: "图标显示尺寸（px 或 CSS 长度）" },
  { name: "default slot", type: "—", default: "—", desc: "可选标签文本，传入后容器自动扩展为图标 + 文字" },
  { name: "$attrs", type: "—", default: "—", desc: "name / aria-label / @click.stop 等透传到隐藏的原生 input" },
  { name: "change", type: "event", default: "—", desc: "选中时触发，分组模式发 value，受控模式发 Boolean true" },
];
</script>

<template>
  <ScExampleBlock title="ScRadio" description="sc 体系单选按钮，与 ScCheckbox 同构：未选 radio_button_unchecked、已选 radio_button_checked。隐藏的原生 input[type=radio] 覆盖组件区域，保留键盘聚焦、表单与无障碍语义；同 name 分组互斥，颜色走 --sc-primary / --sc-on-surface-hint，图标尺寸默认 20px。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-direction: column; gap: 14px; width: 100%; max-width: 320px">
      <div style="display: flex; flex-direction: column; gap: 8px">
        <ScRadio v-model="picked" name="demo-radio-group" value="a">选项 A</ScRadio>
        <ScRadio v-model="picked" name="demo-radio-group" value="b">选项 B</ScRadio>
        <ScRadio v-model="picked" name="demo-radio-group" value="c" disabled>选项 C（禁用）</ScRadio>
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">
          当前选中：{{ picked }}
        </span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px">
        <ScRadio :checked="single" :size="16" aria-label="受控示例" @change="single = $event" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface)">
          受控 :checked + @change（16px）：{{ single ? "已选" : "未选" }}
        </span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px">
        <ScRadio v-model="picked" name="demo-radio-icon" value="b" aria-label="纯图标示例" />
        <span style="font-size: var(--sc-font-md); color: var(--sc-on-surface-variant)">
          纯图标（24x24 热区）
        </span>
      </div>
    </div>
  </ScExampleBlock>
</template>
