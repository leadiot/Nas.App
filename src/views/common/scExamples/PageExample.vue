<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScAppBar from "@/components/ScAppBar.vue";
import ScNoticeBar from "@/components/ScNoticeBar.vue";
import ScPage from "@/components/ScPage.vue";

const platform = ref("desktop");
const layout = ref("normal");

const code = `<script setup>
import ScPage from "@/components/ScPage.vue";
<\/script>

<template>
  <!-- 页面只声明自己；移动端 appbar / 全局通知 / 分段由宿主 MobileLayout 统一渲染 -->
  <ScPage title="示例页面" description="副标题（桌面页头）" layout="normal">
    <template #actions>
      <ScButton size="small">刷新</ScButton>
    </template>

    <p>页面内容（默认槽，也可用 #body）</p>

    <template #footer>
      <ScButton>底部操作</ScButton>
    </template>
  </ScPage>
</template>

<!-- 宿主侧（应用里只有这一份，页面无需重复） -->
<ScAppBar :title="meta.title" :show-back="meta.showBack" :actions="meta.actions" @back="onAppBarBack" />
<ScNoticeBar :items="globalNotices" />`;

const propsInfo = [
  { name: "title", type: "string", default: '""', desc: "页面标题；移动端空时回退动态标题 / 导航标题" },
  { name: "description", type: "string", default: '""', desc: "桌面页头副标题" },
  { name: "back", type: "boolean | function", default: "自动", desc: "返回按钮；不传时移动端二级页自动显示，点击由宿主走返回栈" },
  { name: "layout", type: "normal | fill | flush | immersive", default: "normal", desc: "布局模式（页面内边距的唯一来源）" },
  { name: "platform", type: "desktop | mobile", default: "自动", desc: "强制外观（预览用）；显式传入时不向宿主注册元数据" },
  { name: "segments / activeSegment", type: "Array / string", default: "null / ''", desc: "分段数据，注册给宿主渲染；不传自动读当前分区" },
  { name: "bodyClass", type: "string | object | array", default: '""', desc: "附加到内容区（非根）的 class" },
  { name: "#actions / #body / #footer / #breadcrumb", type: "slot", default: "—", desc: "操作区 / 主体 / 底栏 / 面包屑；#actions 移动端由宿主 ScAppBar 渲染" },
];
</script>

<template>
  <ScExampleBlock
    title="ScPage"
    description="sc 体系内容页壳：桌面渲染文档式页头，移动端只声明 title / back / actions / segments / layout，由宿主 ScAppBar + ScNoticeBar 统一摆放顶栏与全局通知。页面不再自持 appbar，也不依赖 Teleport。"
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
      <!-- 宿主 chrome 模拟：独立预览里显式组合，真实应用由 MobileLayout 渲染一份 -->
      <template v-if="platform === 'mobile'">
        <ScAppBar title="示例页面" :show-back="true">
          <template #actions>
            <button type="button" class="appbar-btn" aria-label="刷新">
              <ScIcon name="refresh" />
            </button>
          </template>
        </ScAppBar>
        <ScNoticeBar :items="[{ id: 'demo', level: 'warning', messageKey: 'layout.state.offlineModeHint' }]" />
      </template>
      <ScPage
        :platform="platform"
        :layout="layout"
        title="示例页面"
        description="副标题（桌面页头）"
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
