<script setup>
import { ref } from "vue";
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScThumbnail from "@/components/ScThumbnail.vue";

const src = ref("/logo.png");
const broken = ref("/__sc_thumbnail_missing__.png");
const state = ref("loaded");

const code = `<script setup>
import { ref } from "vue";
import ScThumbnail from "@/components/ScThumbnail.vue";

const src = ref("/logo.png");
<\/script>

<template>
  <!-- 常规缩略图：尺寸由外层 class 决定，默认 lazy + object-fit: cover -->
  <ScThumbnail class="thumb" :src="src" alt="封面" />

  <!-- 主图失败时自动切 fallback，再失败显示 defaultIcon 占位 -->
  <ScThumbnail class="thumb" :src="broken" fallback="/logo.png" alt="备用图" />
  <ScThumbnail class="thumb" :src="broken" alt="加载失败" />

  <!-- 单图场景可开启加载中旋转指示器；网格默认关闭避免批量闪烁 -->
  <ScThumbnail class="thumb" :src="src" show-loading @state-change="onState" />
</template>`;

const propsInfo = [
  { name: "src", type: "string", default: '""', desc: "主图地址；为空时直接显示默认图占位" },
  { name: "fallback", type: "string", default: '""', desc: "主图加载失败后的备用地址，与 src 不同才切换" },
  { name: "alt", type: "string", default: '""', desc: "图片 alt 文本" },
  { name: "fit", type: "string", default: '"cover"', desc: "object-fit 值" },
  { name: "loading", type: "string", default: '"lazy"', desc: "原生 loading 属性：lazy | eager" },
  { name: "defaultIcon", type: "string", default: '"image"', desc: "默认图 / 加载失败占位图标" },
  { name: "placeholderSize", type: "number | string", default: "24", desc: "占位图标尺寸" },
  { name: "showLoading", type: "boolean", default: "false", desc: "加载中是否显示旋转指示器（缩略图网格默认关闭）" },
  { name: "load / error / state-change", type: "event", default: "—", desc: "加载成功 / 最终失败 / 状态迁移（loading | loaded | fallback | error）" },
];

const boxStyle = "width: 64px; height: 64px; border-radius: 8px; background: var(--sc-surface-container-low); overflow: hidden";
</script>

<template>
  <ScExampleBlock title="ScThumbnail" description="sc 体系图片缩略图，统一默认图 / 加载中 / 加载失败状态。主图失败先切 fallback，再失败显示 defaultIcon 占位；src 变化时自动重置，避免列表刷新后卡在旧失败态。根容器承载尺寸、圆角与颜色，内部图片绝对填满；缩略图网格默认不闪骨架，单图可开 showLoading。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-wrap: wrap; gap: 16px; align-items: center">
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScThumbnail :style="boxStyle" :src="src" alt="正常" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">正常</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScThumbnail :style="boxStyle" :src="broken" fallback="/logo.png" alt="备用图" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">切备用图</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScThumbnail :style="boxStyle" :src="broken" alt="加载失败" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">失败占位</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScThumbnail :style="boxStyle" :src="src" show-loading alt="加载态" @state-change="state = $event" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">showLoading：{{ state }}</span>
      </div>
    </div>
  </ScExampleBlock>
</template>
