<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";

const platform = ref("desktop");
const layout = ref("normal");

const code = `<script setup>
import ScPage from "@/components/ScPage.vue";
<\/script>

<template>
  <!-- title 用方案 A：每页显式传入；back 不传时移动端二级页自动显示 -->
  <ScPage title="示例页面" description="副标题（桌面页头）" layout="normal">
    <!-- 顶栏操作区 -->
    <template #actions>
      <ScButton size="small">刷新</ScButton>
    </template>

    <!-- 主体内容（默认槽，也可用 #body） -->
    <p>页面内容</p>

    <!-- 底栏 -->
    <template #footer>
      <ScButton>底部操作</ScButton>
    </template>
  </ScPage>
</template>`;

const propsInfo = [
  { name: "title", type: "string", default: '""', desc: "页面标题（方案 A 每页传入；移动端空时回退导航标题）" },
  { name: "description", type: "string", default: '""', desc: "桌面页头副标题" },
  { name: "back", type: "boolean | function", default: "自动", desc: "返回按钮；不传时移动端二级页自动显示" },
  { name: "layout", type: "normal | fill | flush | immersive", default: "normal", desc: "布局模式" },
  { name: "platform", type: "desktop | mobile", default: "自动", desc: "强制平台外观（预览用），留空按 isMobile 判定" },
  { name: "segments / activeSegment", type: "Array / string", default: "null / ''", desc: "移动分段导航，不传自动读当前分区" },
  { name: "bodyClass", type: "string | object | array", default: '""', desc: "附加到内容区（非根）的 class" },
  { name: "#actions / #body / #footer / #breadcrumb", type: "slot", default: "—", desc: "顶栏操作 / 主体 / 底栏 / 面包屑" },
];
</script>

<template>
  <ScExampleBlock
    title="ScPage"
    description="sc 体系页面壳，相当于一个 Activity：统一承载头 / 体 / 尾，一套组件用 data-platform 做桌面与移动的差异化。移动端 appbar 与分段由页面自持，不再依赖 Teleport。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="page-demo-controls">
      <div class="page-demo-controls__group">
        <span>平台</span>
        <ScButton
          v-for="p in ['desktop', 'mobile']"
          :key="p"
          size="small"
          :type="platform === p ? 'primary' : 'default'"
          @click="platform = p"
        >{{ p }}</ScButton>
      </div>
      <div class="page-demo-controls__group">
        <span>布局</span>
        <ScButton
          v-for="l in ['normal', 'fill', 'immersive']"
          :key="l"
          size="small"
          :type="layout === l ? 'primary' : 'default'"
          @click="layout = l"
        >{{ l }}</ScButton>
      </div>
    </div>
    <div class="page-demo-frame" :class="`page-demo-frame--${platform}`">
      <ScPage
        :platform="platform"
        :layout="layout"
        title="示例页面"
        description="副标题（桌面页头）"
        :back="platform === 'mobile'"
        :segments="platform === 'mobile' ? [] : null"
      >
        <template #actions>
          <ScButton size="small" variant="plain"><ScIcon name="refresh" /> 刷新</ScButton>
        </template>
        <p class="page-demo-note">这是 ScPage 的内容槽。切换上方平台 / 布局可观察外观差异。</p>
        <template #footer>
          <ScButton size="small">底部操作</ScButton>
        </template>
      </ScPage>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.page-demo-controls {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
  width: 100%;
  margin-bottom: var(--sc-space-3);
}
.page-demo-controls__group {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-variant);
}
.page-demo-frame {
  width: 100%;
  height: 320px;
  border: 1px solid var(--sc-outline-strong);
  border-radius: var(--sc-radius-md);
  overflow: hidden;
}
.page-demo-frame--mobile {
  max-width: 390px;
}
.page-demo-note {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}
</style>
