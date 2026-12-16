<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScFab from "@/components/ScFab.vue";

const visible = ref(true);

const code = `<script setup>
import ScIcon from "@/components/ScIcon.vue";
import ScFab from "@/components/ScFab.vue";
<\/script>

<template>
  <ScFab aria-label="新增" @click="create">
    <ScIcon name="plus" />
  </ScFab>
</template>`;

const propsInfo = [
  { name: "default", type: "slot", default: "—", desc: "按钮内容，通常放 <ScIcon />" },
  { name: "aria-label", type: "attr", default: "—", desc: "无障碍标签，经 $attrs 透传" },
  { name: "disabled", type: "attr", default: "—", desc: "禁用态，经 $attrs 透传" },
  { name: "@click", type: "event", default: "—", desc: "点击事件，经 $attrs 透传" },
];
</script>

<template>
  <ScExampleBlock
    title="ScFab"
    description="悬浮操作按钮（对齐 Nas.Android FloatingActionButton）。只固化右下角定位、圆形尺寸、品牌色与阴影；显隐与点击交给页面，图标走默认槽。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="demo-hint">
      <p>右下角展示一个 ScFab（fixed 定位，避开底部导航与安全区）。</p>
      <ScButton size="small" @click="visible = !visible">
        {{ visible ? "隐藏" : "显示" }}
      </ScButton>
    </div>

    <ScFab v-if="visible" aria-label="新增" @click="visible = false">
      <ScIcon name="plus" />
    </ScFab>
  </ScExampleBlock>
</template>

<style scoped>
.demo-hint {
  display: flex;
  flex-direction: column;
  gap: 8px;
  align-items: flex-start;
}

.demo-hint p {
  margin: 0;
  font-size: 13px;
  color: var(--sc-on-surface-variant);
}
</style>
