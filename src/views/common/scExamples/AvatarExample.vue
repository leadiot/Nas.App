<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScAvatar from "@/components/ScAvatar.vue";

const src = "/logo.png";
const broken = "/__sc_avatar_missing__.png";

const code = `<script setup>
import ScAvatar from "@/components/ScAvatar.vue";

const src = "/logo.png";
const broken = "/__sc_avatar_missing__.png";
<\/script>

<template>
  <!-- 首字母兜底（联系人 / 账户） -->
  <ScAvatar :size="40" name="Alice" alt="Alice" />

  <!-- 图标兜底 -->
  <ScAvatar :size="56" icon="person" alt="用户" />

  <!-- 图片头像：主图失败先切 fallback，再失败回退首字母 / 图标 -->
  <ScAvatar :size="48" :src="src" name="A" />
  <ScAvatar :size="48" :src="broken" fallback="/logo.png" name="B" />
  <ScAvatar :size="48" :src="broken" name="C" />

  <!-- 圆角方形头像 -->
  <ScAvatar :size="40" shape="rounded" name="D" />
</template>`;

const propsInfo = [
  { name: "src", type: "string", default: '""', desc: "头像图片地址；为空时直接显示首字母或图标" },
  { name: "fallback", type: "string", default: '""', desc: "主图加载失败后的备用地址，与 src 不同才切换" },
  { name: "name", type: "string", default: '""', desc: "兜底首字符来源，取首个 Unicode 字符并转大写" },
  { name: "icon", type: "string", default: '"person"', desc: "name 为空时的兜底图标" },
  { name: "size", type: "number | string", default: "40", desc: "直径（px 或 CSS 长度），也可由外层 class / style 覆盖" },
  { name: "shape", type: "string", default: '"circle"', desc: "circle（圆形）| rounded（圆角方形）" },
  { name: "alt", type: "string", default: '""', desc: "无障碍标签；非空时根容器带 role=img" },
  { name: "loading", type: "string", default: '"lazy"', desc: "原生 loading 属性：lazy | eager" },
  { name: "showLoading", type: "boolean", default: "false", desc: "图片加载中是否显示旋转指示器" },
  { name: "load / error / state-change", type: "event", default: "—", desc: "复用 ScThumbnail 的加载成功 / 最终失败 / 状态迁移事件" },
];
</script>

<template>
  <ScExampleBlock title="ScAvatar" description="sc 体系身份头像，圆形 / 圆角裁切 + 首字母 / 图标兜底。图片状态机复用 ScThumbnail（main → fallback → failed），主图与备用图均失败时回退 name 首字符或 icon；src / fallback 变化自动重置。尺寸由 size prop 或外层 class / style 决定，颜色走 --sc-primary*。"
    :code="code" :props-info="propsInfo">
    <div style="display: flex; flex-wrap: wrap; gap: 16px; align-items: center">
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="40" name="Alice" alt="Alice" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">首字母</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="56" icon="person" alt="用户" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">图标</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="48" :src="src" name="A" alt="正常" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">图片</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="48" :src="broken" fallback="/logo.png" name="B" alt="备用图" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">切备用图</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="48" :src="broken" name="C" alt="加载失败" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">失败回退</span>
      </div>
      <div style="display: flex; flex-direction: column; align-items: center; gap: 6px">
        <ScAvatar :size="40" shape="rounded" name="D" alt="圆角" />
        <span style="font-size: 12px; color: var(--sc-on-surface-variant)">圆角</span>
      </div>
    </div>
  </ScExampleBlock>
</template>
