<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScButton from "@/components/ScButton.vue";
import ScDrawer from "@/components/ScDrawer.vue";

const rightOpen = ref(false);
const leftOpen = ref(false);
const range = ref("30");

const code = `<script setup>
import { ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScDrawer from "@/components/ScDrawer.vue";
import ScSelect from "@/components/ScSelect.vue";

const open = ref(false);
<\/script>

<template>
  <ScButton type="primary" @click="open = true">打开筛选抽屉</ScButton>

  <ScDrawer v-model:open="open" title="高级筛选">
    <label class="field">
      <span>同步范围</span>
      <ScSelect v-model="range">
        <option value="30">最近 30 天</option>
        <option value="all">全部</option>
      </ScSelect>
    </label>
    <template #actions>
      <ScButton @click="open = false">取消</ScButton>
      <ScButton type="primary" @click="open = false">确定</ScButton>
    </template>
  </ScDrawer>
</template>`;

const propsInfo = [
  { name: "v-model:open", type: "boolean", default: "false", desc: "显隐状态（defineModel）" },
  { name: "title", type: "string", default: '""', desc: "标题，也可用 #header 插槽" },
  { name: "width", type: "string", default: '"340px"', desc: "面板宽度" },
  { name: "placement", type: "string", default: '"right"', desc: "停靠边：right / left" },
  { name: "closeOnMask", type: "boolean", default: "true", desc: "点击遮罩是否关闭" },
  { name: "default", type: "slot", default: "—", desc: "抽屉内容（滚动区）" },
  { name: "actions", type: "slot", default: "—", desc: "底部操作区" },
  { name: "@close", type: "event", default: "—", desc: "请求关闭时触发" },
];
</script>

<template>
  <ScExampleBlock
    title="ScDrawer"
    description="桌面侧滑抽屉，只负责抽屉骨架（遮罩 / 标题栏 / 滚动内容 / 底部操作 / 关闭语义）；表单与业务留在页面。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="demo-actions">
      <ScButton type="primary" @click="rightOpen = true">右侧抽屉</ScButton>
      <ScButton @click="leftOpen = true">左侧抽屉</ScButton>
    </div>

    <ScDrawer v-model:open="rightOpen" title="高级筛选">
      <label class="demo-field">
        <span>同步范围</span>
        <ScSelect v-model="range">
          <option value="30">最近 30 天</option>
          <option value="90">最近 90 天</option>
          <option value="all">全部</option>
        </ScSelect>
      </label>
      <template #actions>
        <ScButton @click="rightOpen = false">取消</ScButton>
        <ScButton type="primary" @click="rightOpen = false">确定</ScButton>
      </template>
    </ScDrawer>

    <ScDrawer v-model:open="leftOpen" title="左侧面板" placement="left" width="280px">
      <p class="demo-text">点遮罩、右上关闭按钮或系统返回键都可以关闭抽屉。</p>
      <template #actions>
        <ScButton @click="leftOpen = false">关闭</ScButton>
      </template>
    </ScDrawer>
  </ScExampleBlock>
</template>

<style scoped>
.demo-actions {
  display: flex;
  gap: 8px;
}

.demo-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

.demo-text {
  margin: 0;
  font-size: 13px;
  color: var(--sc-on-surface-variant);
}
</style>
