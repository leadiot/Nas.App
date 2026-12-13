<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScTag from "@/components/ScTag.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";

const lastAction = ref("");

const actions = [
  { key: "detail", label: "详情", variant: "brand" },
  { key: "delete", label: "删除", variant: "danger" },
];

function onAction(action) {
  lastAction.value = action.label;
}

const code = `<script setup>
import ScSwipeRow from "@/components/ScSwipeRow.vue";

const actions = [
  { key: "detail", label: "详情", variant: "brand" },
  { key: "delete", label: "删除", variant: "danger" },
];
<\/script>

<template>
  <!-- 移动端左滑操作行：actions 定义按钮，@action 接收点击 -->
  <ScSwipeRow :actions="actions" :width="80" @action="onAction">
    <div class="list-item">左滑查看更多操作</div>
  </ScSwipeRow>
</template>`;

const propsInfo = [
  { name: "actions", type: "Array", default: "[]", desc: "操作按钮 [{ key, label, variant? }]" },
  { name: "width", type: "number", default: "80", desc: "单个操作按钮宽度（px）" },
  { name: "default", type: "slot", default: "—", desc: "行前景内容" },
  { name: "@action", type: "event", default: "—", desc: "点击某操作，参数为 action 对象" },
  { name: "@click", type: "event", default: "—", desc: "点击前景内容" },
  { name: "open / close / toggle", type: "expose", default: "—", desc: "实例方法，手动展开 / 收起" },
];
</script>

<template>
  <ScExampleBlock
    title="ScSwipeRow"
    description="移动端左滑操作行（sc 前缀样式），对齐原生 SwipeCallback：操作按钮等宽、阈值吸附、同一时刻只展开一行。移动端预览可实际左滑体验。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="swipe-demo">
      <ScSwipeRow :actions="actions" :width="80" @action="onAction">
        <div class="swipe-demo__item">
          <span>旅行照片.jpg</span>
          <ScTag type="primary">图片</ScTag>
        </div>
      </ScSwipeRow>
      <ScSwipeRow :actions="actions" :width="80" @action="onAction">
        <div class="swipe-demo__item">
          <span>会议纪要.md</span>
          <ScTag type="success">文档</ScTag>
        </div>
      </ScSwipeRow>
      <p v-if="lastAction" class="swipe-demo__hint">最近操作：{{ lastAction }}</p>
      <p v-else class="swipe-demo__hint">在移动端左滑行以显示操作按钮</p>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.swipe-demo {
  width: 100%;
}
.swipe-demo__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px;
  border-bottom: 1px solid var(--sc-outline);
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface);
}
.swipe-demo__hint {
  margin: 8px 0 0;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-hint);
}
</style>
