<script setup>
import { computed, ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScAppBar from "@/components/ScAppBar.vue";
import ScNoticeBar from "@/components/ScNoticeBar.vue";

const showBack = ref(true);
const showNotice = ref(true);
const notices = computed(() =>
  showNotice.value
    ? [{ id: "offline", level: "warning", messageKey: "layout.state.offlineModeHint" }]
    : [],
);

const code = `<script setup>
import ScAppBar from "@/components/ScAppBar.vue";
import ScNoticeBar from "@/components/ScNoticeBar.vue";
import { globalNotices } from "@/composables/useGlobalNotices";
<\/script>

<template>
  <!-- 由 MobileLayout 渲染一次；页面用 usePageMeta 声明 title / back / actions -->
  <ScAppBar :title="meta.title" :show-back="meta.showBack" :actions="meta.actions" @back="onAppBarBack">
    <template #actions><button type="button" class="appbar-btn">...</button></template>
  </ScAppBar>
  <ScNoticeBar :items="globalNotices" />
</template>`;

const propsInfo = [
  { name: "ScAppBar.title", type: "string", default: '""', desc: "顶栏标题" },
  { name: "ScAppBar.showBack", type: "boolean", default: "false", desc: "是否显示返回按钮" },
  { name: "ScAppBar.back", type: "function", default: "null", desc: "自定义返回；不传则 emit back 由宿主走返回栈" },
  { name: "ScAppBar.actions", type: "function", default: "null", desc: "() => VNode[]，宿主传入页面注册的 #actions 内容" },
  { name: "ScAppBar.#actions", type: "slot", default: "—", desc: "独立预览直接写按钮（优先于 actions prop）" },
  { name: "ScNoticeBar.items", type: "Array", default: "[]", desc: "[{ id, level, messageKey | message, actionLabelKey?, onAction?, dismissible? }]" },
  { name: "useGlobalNotices", type: "composable", default: "—", desc: "globalNotices 派生 session.offline，pushNotice / dismissNotice 管理业务通知" },
];
</script>

<template>
  <ScExampleBlock
    title="ScAppBar / ScNoticeBar"
    description="宿主 chrome：品牌色顶栏与全局持续状态通知条，由 MobileLayout 在页面之外渲染一次。页面只声明元数据，不自行渲染顶栏；通知与 ScToast（瞬时浮层）分工。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="appbar-demo-controls">
      <ScButton size="small" :type="showBack ? 'primary' : 'default'" @click="showBack = !showBack">
        返回按钮 {{ showBack ? "开" : "关" }}
      </ScButton>
      <ScButton size="small" :type="showNotice ? 'primary' : 'default'" @click="showNotice = !showNotice">
        离线通知 {{ showNotice ? "开" : "关" }}
      </ScButton>
    </div>
    <div class="appbar-demo-frame">
      <ScAppBar title="示例页面" :show-back="showBack">
        <template #actions>
          <button type="button" class="appbar-btn" aria-label="刷新"><ScIcon name="refresh" /></button>
          <button type="button" class="appbar-btn" aria-label="更多"><ScIcon name="more" /></button>
        </template>
      </ScAppBar>
      <ScNoticeBar :items="notices" />
      <p class="appbar-demo-note">
        这里是页面内容区。appbar 与通知条都在宿主层，切换页面不会重复渲染，离线横幅也不会跑到品牌栏之上。
      </p>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.appbar-demo-controls {
  display: flex;
  gap: var(--sc-space-2);
  width: 100%;
  margin-bottom: var(--sc-space-3);
}
.appbar-demo-frame {
  width: 100%;
  max-width: 390px;
  border: 1px solid var(--sc-outline-strong);
  border-radius: var(--sc-radius-md);
  overflow: hidden;
}
.appbar-demo-note {
  margin: 0;
  padding: var(--sc-space-3) var(--sc-space-4);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
  line-height: 1.6;
}
</style>
