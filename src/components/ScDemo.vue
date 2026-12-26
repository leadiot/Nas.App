<!--
 * ScDemo —— sc 组件体系预览台（开发期 /sc-demo.html）。
 * 一个页面集中展示：5 色板 × 明暗 × 桌面/移动平台切换，以及全部基础与平台组件。
 * 用于验证数据令牌（sc-*）在任意色板/主题组合下的一致性，不进入生产包。
-->
<script setup>
import { ref } from "vue";
import { applyPalette, paletteOptions } from "@/palettes";
import { applyTheme } from "@/theme";
import ScPage from "./ScPage.vue";
import ScButton from "./ScButton.vue";
import ScInput from "./ScInput.vue";
import ScTag from "./ScTag.vue";
import ScCard from "./ScCard.vue";
import ScDialog from "./ScDialog.vue";
import ScChoiceDialog from "./ScChoiceDialog.vue";
import ScTable from "./ScTable.vue";
import ScIcon from "./ScIcon.vue";
import ScTabs from "./ScTabs.vue";
import ScSegmented from "./ScSegmented.vue";
import ScPopupMenu from "./ScPopupMenu.vue";
import ScSwitch from "./ScSwitch.vue";
import ScInputGroup from "./ScInputGroup.vue";
import ScLoadMore from "./ScLoadMore.vue";
import ScFullscreenDialog from "./ScFullscreenDialog.vue";
import ScToast from "./ScToast.vue";
import ScAppBar from "./ScAppBar.vue";
import ScNoticeBar from "./ScNoticeBar.vue";
import { showToast, toastError, toastSuccess } from "@/composables/useToast";

const palette = ref("china");
const theme = ref("light");
const platform = ref("desktop");

const dialogOpen = ref(false);
const demoChoiceOpen = ref(false);
const demoChoiceValue = ref("local");
const demoChoiceKey = ref("");
const fullscreenOpen = ref(false);
const keyword = ref("");
const demoTab = ref("local");
const demoSegment = ref(null);
const demoMenuKey = ref("");
const demoSwitch = ref(true);
const demoSearch = ref("");
const demoGroupResult = ref("");

const demoLoadRows = ref(Array.from({ length: 3 }, (_, i) => `记录 ${i + 1}`));
const demoLoadLoading = ref(false);
const demoLoadHasMore = ref(true);
let demoLoadTimer = null;

function demoLoadMore() {
  if (demoLoadLoading.value || !demoLoadHasMore.value) return;
  demoLoadLoading.value = true;
  clearTimeout(demoLoadTimer);
  demoLoadTimer = setTimeout(() => {
    const next = Math.min(demoLoadRows.value.length + 3, 8);
    demoLoadRows.value = Array.from({ length: next }, (_, i) => `记录 ${i + 1}`);
    demoLoadHasMore.value = next < 8;
    demoLoadLoading.value = false;
  }, 600);
}

function applyDemoSearch() {
  demoGroupResult.value = demoSearch.value ? `已搜索：${demoSearch.value}` : "关键字为空";
}
const demoTabs = [
  { key: "local", label: "本地" },
  { key: "remote", label: "远端" },
  { key: "cloud", label: "云盘", disabled: true },
];

const demoSegments = [
  { key: null, label: "全部" },
  { key: "todo", label: "待处理" },
  { key: "doing", label: "进行中" },
  { key: "done", label: "已完成", disabled: true },
];

const demoMenuItems = [
  { key: "sync", label: "同步" },
  { key: "selectAll", label: "全选" },
  { key: "export", label: "导出" },
  { key: "soon", label: "稍后开放", disabled: true },
];

const demoChoiceItems = [
  { key: "local", labelKey: "settings.language.followSystem" },
  { key: "remote", label: "远端文件（直接文案）" },
  { key: "cloud", labelKey: "common.space.public" },
  { key: "soon", label: "稍后开放", disabled: true },
];

function onDemoChoice(key) {
  demoChoiceKey.value = key;
  demoChoiceValue.value = key;
  demoChoiceOpen.value = false;
}

function choosePalette(value) {
  palette.value = value;
  applyPalette(value);
}
function chooseTheme(value) {
  theme.value = value;
  applyTheme(value);
}

const columns = [
  { key: "name", label: "common.field.name", minWidth: 160 },
  { key: "size", label: "common.field.size", width: 110 },
  { key: "type", label: "common.field.type", width: 100 },
];
const rows = [
  { id: 1, name: " photographs.zip", size: "12.4 MB", type: "ZIP" },
  { id: 2, name: "旅行计划.md", size: "8 KB", type: "MD" },
  { id: 3, name: "会议录像.mp4", size: "326 MB", type: "MP4" },
  { id: 4, name: "记账表.xlsx", size: "54 KB", type: "XLSX" },
];

const ICON_SAMPLES = [
  "folder", "draft", "search", "refresh", "add", "close", "check", "download",
  "edit", "delete", "send", "lock", "image", "music_note", "play_arrow", "call",
  "calendar_month", "group", "globe", "notes", "gamepad", "scan", "github", "gitee",
];
</script>

<template>
  <div class="demo" :data-platform="platform">
    <!-- 顶部控制条 -->
    <div class="demo-bar">
      <span class="demo-bar__title">Sc 组件预览</span>
      <div class="demo-bar__group">
        <span class="demo-bar__label">色板</span>
        <button
          v-for="opt in paletteOptions"
          :key="opt.value"
          type="button"
          class="demo-chip"
          :class="{ active: palette === opt.value }"
          @click="choosePalette(opt.value)"
        >
          {{ opt.value }}
        </button>
      </div>
      <div class="demo-bar__group">
        <span class="demo-bar__label">主题</span>
        <button
          v-for="t in ['light', 'dark']"
          :key="t"
          type="button"
          class="demo-chip"
          :class="{ active: theme === t }"
          @click="chooseTheme(t)"
        >
          {{ t }}
        </button>
      </div>
      <div class="demo-bar__group">
        <span class="demo-bar__label">平台</span>
        <button
          v-for="p in ['desktop', 'mobile']"
          :key="p"
          type="button"
          class="demo-chip"
          :class="{ active: platform === p }"
          @click="platform = p"
        >
          {{ p }}
        </button>
      </div>
    </div>

    <!-- ScPage 形态预览：移动端显式组合宿主 chrome，模拟 MobileLayout 的一层 -->
    <div class="demo-section">
      <h2>ScPage（{{ platform }}）</h2>
      <div class="demo-frame" :class="`demo-frame--${platform}`">
        <template v-if="platform === 'mobile'">
          <ScAppBar title="示例页面" :show-back="true">
            <template #actions>
              <button type="button" class="appbar-btn" aria-label="刷新"><ScIcon name="refresh" /></button>
            </template>
          </ScAppBar>
          <ScNoticeBar :items="[{ id: 'demo', level: 'warning', messageKey: 'layout.state.offlineModeHint' }]" />
        </template>
        <ScPage
          :platform="platform"
          title="示例页面"
          description="标题采用方案 A，每页显式传入"
        >
          <template #actions>
            <ScButton size="small" variant="plain">
              <ScIcon name="refresh" /> 刷新
            </ScButton>
          </template>
          <p class="demo-note">这是 ScPage 的内容区（默认槽）。移动端 appbar / 分段 / 全局通知由宿主统一渲染。</p>
          <template #footer>
            <ScButton>底部操作</ScButton>
          </template>
        </ScPage>
      </div>
    </div>

    <!-- 按钮 -->
    <div class="demo-section">
      <h2>ScButton</h2>
      <div class="demo-row">
        <ScButton>默认</ScButton>
        <ScButton type="primary">主要</ScButton>
        <ScButton type="success">成功</ScButton>
        <ScButton type="warning">警告</ScButton>
        <ScButton type="danger">危险</ScButton>
        <ScButton type="info">信息</ScButton>
      </div>
      <div class="demo-row">
        <ScButton type="primary" variant="plain">浅底</ScButton>
        <ScButton type="primary" variant="text">文字</ScButton>
        <ScButton type="primary" round>圆角</ScButton>
        <ScButton type="primary" size="large">大号</ScButton>
        <ScButton type="primary" size="small">小号</ScButton>
        <ScButton type="primary" loading>加载</ScButton>
        <ScButton type="danger" disabled>禁用</ScButton>
        <ScButton type="primary" circle><ScIcon name="add" /></ScButton>
        <ScButton icon><ScIcon name="view_column" /></ScButton>
        <ScButton icon variant="text"><ScIcon name="close" /></ScButton>
      </div>
    </div>

    <!-- 输入与标签 -->
    <div class="demo-section">
      <h2>ScInput / ScTag</h2>
      <div class="demo-row">
        <ScInput v-model="keyword" clearable placeholder="可清空的输入框" />
        <ScInput placeholder="带前缀" disabled value="禁用状态" />
      </div>
      <div class="demo-row">
        <ScTag>默认</ScTag>
        <ScTag type="primary">主要</ScTag>
        <ScTag type="success">成功</ScTag>
        <ScTag type="warning">警告</ScTag>
        <ScTag type="danger">危险</ScTag>
        <ScTag type="primary" variant="solid">实心</ScTag>
        <ScTag type="primary" variant="outline">描边</ScTag>
      </div>
    </div>

    <!-- 输入拼合 -->
    <div class="demo-section">
      <h2>ScInputGroup</h2>
      <div class="demo-row">
        <ScInputGroup>
          <input v-model="demoSearch" class="input" type="search" placeholder="输入关键字" style="width: 160px"
            @keyup.enter="applyDemoSearch" />
          <ScButton type="primary" @click="applyDemoSearch">搜索</ScButton>
        </ScInputGroup>
        <ScInputGroup>
          <ScInput v-model="demoSearch" clearable placeholder="ScInput 版本" />
          <ScButton>搜索</ScButton>
        </ScInputGroup>
        <ScInputGroup>
          <input class="input" placeholder="路径或名称" style="width: 140px" />
          <ScButton>浏览</ScButton>
          <ScButton>清空</ScButton>
        </ScInputGroup>
      </div>
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        {{ demoGroupResult || "输入框与按钮拼成一体：间隙 0、接缝无圆角、聚焦时抬高层级" }}
      </p>
    </div>

    <!-- 卡片 -->
    <div class="demo-section">
      <h2>ScCard</h2>
      <div class="demo-row">
        <ScCard hoverable style="width: 220px">
          <template #header><strong>卡片标题</strong></template>
          <span>对齐 Android MaterialCardView，圆角 + 描边 + 轻阴影。</span>
          <template #footer>
            <ScButton type="primary" size="small" block>操作</ScButton>
          </template>
        </ScCard>
      </div>
    </div>

    <!-- 选项卡 -->
    <div class="demo-section">
      <h2>ScTabs</h2>
      <ScTabs v-model="demoTab" :items="demoTabs" aria-label="搜索范围" />
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前选中：{{ demoTab }}（桌面带下划线，移动端纯文字变色）
      </p>
    </div>

    <!-- 分段选择器 -->
    <div class="demo-section">
      <h2>ScSegmented</h2>
      <ScSegmented v-model="demoSegment" :items="demoSegments" aria-label="状态筛选" />
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前筛选：{{ demoSegment === null ? "全部" : demoSegment }}（桌面 28px，移动端 34px）
      </p>
    </div>

    <!-- 锚定弹出菜单 -->
    <div class="demo-section">
      <h2>ScPopupMenu</h2>
      <div class="demo-row" style="justify-content: flex-start; gap: 12px; padding: 4px 8px; border-radius: var(--sc-radius-md); background: var(--sc-secondary)">
        <span style="color: var(--sc-on-secondary); font-size: var(--sc-font-lg)">应用标题（内置触发）</span>
        <ScPopupMenu :items="demoMenuItems" align="end" @select="demoMenuKey = $event" />
      </div>
      <div class="demo-row" style="justify-content: flex-start; margin-top: 12px">
        <ScPopupMenu :items="demoMenuItems" @select="demoMenuKey = $event">
          <template #trigger="{ bind }">
            <ScButton v-bind="bind">自定义触发<span class="sc-popup-menu__caret" /></ScButton>
          </template>
        </ScPopupMenu>
      </div>
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        最近选中：{{ demoMenuKey || "—" }}（返回键 / 外部点击 / Escape 收起）
      </p>
    </div>

    <!-- 开关 -->
    <div class="demo-section">
      <h2>ScSwitch</h2>
      <div class="demo-row">
        <ScSwitch v-model="demoSwitch" aria-label="示例开关" />
        <ScSwitch :model-value="false" aria-label="关闭的开关" />
        <ScSwitch :model-value="true" disabled aria-label="禁用的开关" />
        <span style="font-size: var(--sc-font-sm); color: var(--sc-on-surface-variant)">
          当前：{{ demoSwitch ? "开" : "关" }}（桌面 40x22，移动端 44x26）
        </span>
      </div>
    </div>

    <!-- 表格 -->
    <div class="demo-section">
      <h2>ScTable</h2>
      <ScTable :columns="columns" :rows="rows" :selectable="true" />
    </div>

    <!-- 上滑加载更多（移动专属） -->
    <div class="demo-section">
      <h2>ScLoadMore（移动）</h2>
      <div class="view demo-load">
        <div v-for="row in demoLoadRows" :key="row" class="demo-load__row">{{ row }}</div>
        <ScLoadMore
          :loading="demoLoadLoading"
          :has-more="demoLoadHasMore"
          :count="demoLoadRows.length"
          @load="demoLoadMore"
        />
      </div>
      <p class="demo-note" style="margin-top: 8px">滚动到底部触发 @load，共 8 条；已加载 {{ demoLoadRows.length }} 条。</p>
    </div>

    <!-- 对话框 -->
    <div class="demo-section">
      <h2>ScDialog</h2>
      <ScButton type="primary" @click="dialogOpen = true">打开对话框</ScButton>
      <ScDialog v-model:open="dialogOpen" title="示例对话框">
        <p>ScDialog 只负责对话框一致性：遮罩、标题、关闭语义，不接管 Activity。</p>
        <template #actions>
          <ScButton @click="dialogOpen = false">取消</ScButton>
          <ScButton type="primary" @click="dialogOpen = false">确定</ScButton>
        </template>
      </ScDialog>
    </div>

    <!-- 单选弹层 -->
    <div class="demo-section">
      <h2>ScChoiceDialog</h2>
      <ScButton type="primary" @click="demoChoiceOpen = true">打开选择弹层</ScButton>
      <p style="margin: 12px 4px 0; color: var(--sc-on-surface-variant); font-size: var(--sc-font-sm)">
        当前值：{{ demoChoiceValue }}；最近选中：{{ demoChoiceKey || "—" }}
        （组件只发 select，值与关窗由页面掌控）
      </p>
      <ScChoiceDialog v-model:open="demoChoiceOpen" title="选择示例" :items="demoChoiceItems"
        :value="demoChoiceValue" @select="onDemoChoice" />
    </div>

    <!-- 全屏 Activity 风格窗口（移动专属） -->
    <div class="demo-section">
      <h2>ScFullscreenDialog（移动）</h2>
      <ScButton type="primary" @click="fullscreenOpen = true">打开全屏窗口</ScButton>
      <ScFullscreenDialog v-model:open="fullscreenOpen" title="内容较多的窗口">
        <template #actions>
          <button type="button" @click="fullscreenOpen = false"><ScIcon name="check" /></button>
        </template>
        <div style="padding: 16px; border: 1px solid var(--sc-outline); border-radius: var(--sc-radius-md); background: var(--sc-surface)">
          <p v-for="i in 10" :key="i">第 {{ i }} 段内容：滚动区由组件提供，appbar 与返回按钮固定。</p>
        </div>
        <template #footer>
          <div style="display: flex; gap: 12px; padding: 12px 16px; background: var(--sc-surface)">
            <ScButton style="flex: 1" @click="fullscreenOpen = false">取消</ScButton>
            <ScButton style="flex: 1" type="primary" @click="fullscreenOpen = false">确定</ScButton>
          </div>
        </template>
      </ScFullscreenDialog>
      <p class="demo-note" style="margin-top: 8px">全屏覆盖 + 品牌色 appbar + 返回箭头；系统返回键与箭头走同一 useBackHandler。</p>
    </div>

    <!-- 图标 -->
    <div class="demo-section">
      <h2>ScIcon（精选）</h2>
      <div class="demo-icons">
        <div v-for="name in ICON_SAMPLES" :key="name" class="demo-icon">
          <ScIcon :name="name" />
          <span>{{ name }}</span>
        </div>
      </div>
    </div>

    <!-- 轻提示 -->
    <div class="demo-section">
      <h2>ScToast</h2>
      <div style="display: flex; flex-wrap: wrap; gap: var(--sc-space-2)">
        <ScButton @click="showToast('已开始同步')">普通提示</ScButton>
        <ScButton type="primary" @click="toastSuccess('保存成功')">成功提示</ScButton>
        <ScButton type="danger" @click="toastError('同步失败，请稍后重试')">错误提示</ScButton>
      </div>
    </div>

    <ScToast />
  </div>
</template>

<style scoped>
.demo {
  min-height: 100%;
  padding: 20px 24px 60px;
}
.demo-bar {
  position: sticky;
  top: 0;
  z-index: 20;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 16px;
  padding: 12px 16px;
  margin-bottom: 20px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
  box-shadow: var(--sc-shadow-sm);
}
.demo-bar__title {
  font-size: var(--sc-font-lg);
  font-weight: 600;
}
.demo-bar__group {
  display: flex;
  align-items: center;
  gap: 6px;
}
.demo-bar__label {
  font-size: var(--sc-font-xs);
  color: var(--sc-on-surface-hint);
}
.demo-chip {
  padding: 4px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-pill);
  background: var(--sc-surface);
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-xs);
  cursor: pointer;
}
.demo-chip.active {
  border-color: var(--sc-primary);
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
}
.demo-section {
  margin-bottom: 28px;
}
.demo-section h2 {
  margin-bottom: 12px;
  font-size: var(--sc-font-lg);
  font-weight: 600;
}
.demo-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}
.demo-note {
  margin: 0;
  color: var(--sc-on-surface-variant);
  font-size: var(--sc-font-sm);
}
.demo-frame {
  max-width: 720px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  overflow: hidden;
}
.demo-frame--mobile {
  max-width: 390px;
  min-height: 320px;
}
.demo-load {
  max-width: 320px;
  height: 160px;
  overflow-y: auto;
  padding: 0;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface);
}
.demo-load__row {
  padding: 8px 12px;
  border-bottom: 1px solid var(--sc-outline);
  color: var(--sc-on-surface);
  font-size: var(--sc-font-sm);
}
.demo-icons {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
  gap: 10px;
}
.demo-icon {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 12px 6px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  color: var(--sc-on-surface-variant);
  font-size: 11px;
}
.demo-icon svg {
  width: 24px;
  height: 24px;
  color: var(--sc-primary);
}
</style>
