<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";

const code = `<script setup>
import ScCard from "@/components/ScCard.vue";
<\/script>

<template>
  <ScCard hoverable>
    <template #header><strong>卡片标题</strong></template>
    卡片内容：圆角 + 描边 + 轻阴影，对齐 Android MaterialCardView。
    <template #footer>
      <!-- 底部操作区 -->
    </template>
  </ScCard>

  <!-- flush：无内边距 / gap 且裁圆角，适合自带内边距、头部带通栏分隔线的面板 -->
  <ScCard flush>
    <header class="panel-head" style="padding: 14px 18px; border-bottom: 1px solid var(--sc-outline)">
      <h2>面板标题</h2>
    </header>
    <div style="padding: 14px">面板内容自己控制内边距。</div>
  </ScCard>

  <!-- bare：纯外壳，等价旧 .mobile-card，内部布局与子元素结构完全自管 -->
  <ScCard bare class="my-row" style="display: flex; align-items: center; gap: 12px; padding: 12px">
    <span class="cell-icon">A</span>
    <span class="cell-body">标题与副标题由页面自己的类控制</span>
  </ScCard>
</template>`;

const propsInfo = [
  { name: "hoverable", type: "boolean", default: "false", desc: "悬停时抬升阴影" },
  { name: "flush", type: "boolean", default: "false", desc: "去内边距 / gap 并裁圆角，用于面板型卡片" },
  { name: "bare", type: "boolean", default: "false", desc: "纯外壳：无 display/padding/gap、不包 body，等价旧 .mobile-card" },
  { name: "header", type: "slot", default: "—", desc: "卡片头部" },
  { name: "default", type: "slot", default: "—", desc: "卡片主体内容" },
  { name: "footer", type: "slot", default: "—", desc: "卡片底部操作区" },
];
</script>

<template>
  <ScExampleBlock
    title="ScCard"
    description="sc 体系卡片容器，圆角 + 描边 + 轻阴影，对齐 Android MaterialCardView。"
    :code="code"
    :props-info="propsInfo"
  >
    <ScCard hoverable style="width: 240px">
      <template #header><strong>卡片标题</strong></template>
      <span>卡片内容区，可放任意结构与 Sc 组件。</span>
      <template #footer>
        <ScButton type="primary" size="small" block>操作</ScButton>
      </template>
    </ScCard>
    <ScCard style="width: 240px">
      <template #header><strong>静态卡片</strong></template>
      <span>不加 hoverable 时无悬停效果。</span>
    </ScCard>
    <div style="width: 240px">
      <p style="margin: 0 0 6px; font-size: var(--sc-font-xs); color: var(--sc-on-surface-hint)">flush（面板型）</p>
      <ScCard flush>
        <header style="padding: 10px 12px; border-bottom: 1px solid var(--sc-outline); font-weight: 600">面板标题</header>
        <div style="padding: 12px">内容内边距由自身控制</div>
      </ScCard>
    </div>
    <div style="width: 240px" data-platform="mobile">
      <p style="margin: 0 0 6px; font-size: var(--sc-font-xs); color: var(--sc-on-surface-hint)">bare（纯外壳）</p>
      <ScCard bare style="display: flex; align-items: center; gap: 10px; padding: 12px">
        <span style="display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: 50%; background: var(--sc-primary-soft); color: var(--sc-primary); font-weight: 700">A</span>
        <span>内部 display / padding 完全自管</span>
      </ScCard>
    </div>
  </ScExampleBlock>
</template>
