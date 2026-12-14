<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPanel from "@/components/ScPanel.vue";

const surface = ref(true);
const rows = Array.from({ length: 20 }, (_, i) => `第 ${i + 1} 行数据`);

const code = `<script setup>
import ScPage from "@/components/ScPage.vue";
import ScPanel from "@/components/ScPanel.vue";
<\/script>

<template>
  <!-- flush + fill 让 body 有确定高度，ScPanel 才能建立「头固定 / 体滚动 / 尾固定」的链路 -->
  <ScPage layout="flush" fill>
    <ScPanel surface>
      <template #header>
        <!-- 面包屑 / 工具栏 / 筛选，固定不滚 -->
      </template>

      <!-- 默认槽即数据主体：占满剩余高度，超出在内部滚动 -->
      <ScList> ... </ScList>

      <template #footer>
        <!-- 批量操作栏 / 返回上层，固定不滚 -->
      </template>
    </ScPanel>
  </ScPage>
</template>`;

const propsInfo = [
  { name: "surface", type: "boolean", default: "false", desc: "开启白色表面（--sc-surface），用于全宽列表页白底贴边" },
  { name: "#header", type: "slot", default: "—", desc: "固定头部（flex:none），放面包屑 / 工具栏 / 筛选" },
  { name: "默认槽", type: "slot", default: "—", desc: "数据主体：flex:1 + min-height:0 + overflow-y:auto，唯一滚动承载层" },
  { name: "#footer", type: "slot", default: "—", desc: "固定底部（flex:none），放批量操作栏 / 返回上层" },
];
</script>

<template>
  <ScExampleBlock
    title="ScPanel"
    description="sc 体系的「占满 + 单一滚动层」内容容器。建立从外到内的高度链路，让头部固定、数据区铺满并内部滚动、底部固定成为默认骨架。背景归容器不归 ScList：surface 开白色表面，透明时可作纯布局容器。需放在 ScPage（layout=fill，或 flush + fill）的 body 内才会真正铺满。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="panel-demo-controls">
      <ScButton size="small" :type="surface ? 'primary' : 'default'" @click="surface = !surface">
        surface：{{ surface ? "开" : "关" }}
      </ScButton>
      <span class="panel-demo-hint">头部 / 底部固定，中间列表在 300px 框内滚动</span>
    </div>
    <div class="panel-demo-frame">
      <ScPanel :surface="surface">
        <template #header>
          <div class="panel-demo-header">
            <ScIcon name="folder" />
            <span>面包屑 / 工具栏（固定）</span>
          </div>
        </template>

        <ul class="panel-demo-list">
          <li v-for="row in rows" :key="row">{{ row }}</li>
        </ul>

        <template #footer>
          <div class="panel-demo-footer">底部操作栏（固定）</div>
        </template>
      </ScPanel>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.panel-demo-controls {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  margin-bottom: var(--sc-space-3);
}
.panel-demo-hint {
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-variant);
}
.panel-demo-frame {
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 390px;
  height: 300px;
  border: 1px solid var(--sc-outline-strong);
  border-radius: var(--sc-radius-md);
  overflow: hidden;
  background: var(--sc-surface);
}
.panel-demo-header {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 10px 12px;
  font-size: var(--sc-font-sm);
  font-weight: 600;
  border-bottom: 1px solid var(--sc-divider);
}
.panel-demo-list {
  margin: 0;
  padding: 0;
  list-style: none;
}
.panel-demo-list li {
  padding: 10px 12px;
  border-bottom: 1px solid var(--sc-divider);
  font-size: var(--sc-font-sm);
}
.panel-demo-footer {
  padding: 10px 12px;
  font-size: var(--sc-font-sm);
  text-align: center;
  border-top: 1px solid var(--sc-divider);
}
</style>
