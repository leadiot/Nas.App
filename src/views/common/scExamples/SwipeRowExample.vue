<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";

const lastAction = ref("");

const actions = [
  { key: "detail", label: "详情", variant: "brand" },
  { key: "delete", label: "删除", variant: "danger" },
];

const rows = [
  { id: 1, name: "旅行照片.jpg", meta: "图片 · 4.2 MB" },
  { id: 2, name: "会议纪要.md", meta: "文档 · 昨天" },
];

// @action 收到的是 action.key（字符串），不是 action 对象
function onAction(key) {
  lastAction.value = actions.find((item) => item.key === key)?.label ?? key;
}

const code = `<script setup>
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSwipeRow from "@/components/ScSwipeRow.vue";

const actions = [
  { key: "detail", label: "详情", variant: "brand" },
  { key: "delete", label: "删除", variant: "danger" },
];
<\/script>

<template>
  <!-- ScList 管分隔线与内建加载 / 空态，默认槽直接放 ScSwipeRow -->
  <ScList :loading="loading" :empty="!rows.length">
    <ScSwipeRow v-for="row in rows" :key="row.id"
      :actions="actions" :width="80"
      @action="onAction(row, $event)" @click="onRowClick(row)">
      <!-- 前景层只放展示骨架；点击事件统一绑在 ScSwipeRow 上 -->
      <ScListItem :title="row.name" :subtitle="row.meta" :arrow="false">
        <template #icon><ScIcon name="draft" /></template>
      </ScListItem>
    </ScSwipeRow>
  </ScList>
</template>`;

const propsInfo = [
  { name: "actions", type: "Array", default: "[]", desc: "操作按钮 [{ key, label, variant? }]" },
  { name: "width", type: "number", default: "80", desc: "单个操作按钮宽度（px）" },
  { name: "default", type: "slot", default: "—", desc: "行前景内容" },
  { name: "@action", type: "event", default: "—", desc: "点击某操作，参数为 action.key（字符串）" },
  { name: "@click", type: "event", default: "—", desc: "点击前景内容；与 ScListItem 上的 @click 二选一" },
  { name: "open / close / toggle", type: "expose", default: "—", desc: "实例方法，手动展开 / 收起" },
];
</script>

<template>
  <ScExampleBlock
    title="ScSwipeRow"
    description="移动端左滑操作行（sc 前缀样式），对齐原生 SwipeCallback：操作按钮等宽、阈值吸附、同一时刻只展开一行。可直接放进 ScList 默认槽，前景层用 ScListItem 承载展示骨架；移动端预览可实际左滑体验。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="swipe-demo">
      <div class="swipe-demo__list">
        <ScList>
          <ScSwipeRow v-for="row in rows" :key="row.id" :actions="actions" :width="80" @action="onAction">
            <ScListItem :title="row.name" :subtitle="row.meta" :arrow="false">
              <template #icon><ScIcon name="draft" /></template>
            </ScListItem>
          </ScSwipeRow>
        </ScList>
      </div>
      <p v-if="lastAction" class="swipe-demo__hint">最近操作：{{ lastAction }}</p>
      <p v-else class="swipe-demo__hint">在移动端左滑行以显示操作按钮</p>
      <p class="swipe-demo__hint">组合要点：@action 收到 key 字符串；点击只绑在 ScSwipeRow 上，ScListItem 不再重复绑 @click。</p>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.swipe-demo {
  width: 100%;
  max-width: 420px;
}
.swipe-demo__list {
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  overflow: hidden;
}
.swipe-demo__hint {
  margin: 8px 0 0;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-hint);
}
</style>
