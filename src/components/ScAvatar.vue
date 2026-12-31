<!--
 * ScAvatar —— sc 体系身份头像，圆形 / 圆角裁切 + 首字母 / 图标兜底。
 * 图片状态机复用 ScThumbnail（main → fallback → failed），失败或无地址时回退到
 * name 首字符（联系人 / 账户首字母）或 icon（默认 person），不重复实现图片加载逻辑。
 * 尺寸由 size prop 或外层 class / style 决定（--sc-avatar-size），颜色走 --sc-primary*。
 -->
<script setup>
import { computed, ref, watch } from "vue";
import ScIcon from "./ScIcon.vue";
import ScThumbnail from "./ScThumbnail.vue";

const props = defineProps({
  src: { type: String, default: "" },
  /** 主图加载失败后的备用地址 */
  fallback: { type: String, default: "" },
  /** 兜底显示的首字符来源，取首个 Unicode 字符并转大写 */
  name: { type: String, default: "" },
  /** name 为空时的兜底图标 */
  icon: { type: String, default: "person" },
  /** 直径（px 或其他 CSS 长度），默认 40 */
  size: { type: [Number, String], default: 40 },
  /** circle（默认）| rounded */
  shape: { type: String, default: "circle" },
  alt: { type: String, default: "" },
  loading: { type: String, default: "lazy" },
  /** 图片加载中是否显示旋转指示器 */
  showLoading: { type: Boolean, default: false },
});

const emit = defineEmits(["load", "error", "state-change"]);

const failed = ref(false);
const hasSrc = computed(() => Boolean(props.src || props.fallback));

watch(
  () => `${props.src}|${props.fallback}`,
  () => {
    failed.value = false;
  },
);

const initial = computed(() => {
  const chars = Array.from(String(props.name || "").trim());
  return chars.length ? chars[0].toUpperCase() : "";
});

const rootStyle = computed(() => ({
  "--sc-avatar-size": typeof props.size === "number" ? `${props.size}px` : String(props.size || "40px"),
}));

const iconSize = computed(() => "calc(var(--sc-avatar-size, 40px) * 0.5)");

function onStateChange(state) {
  if (state === "error") failed.value = true;
  emit("state-change", state);
}
</script>

<template>
  <span
    class="sc-avatar"
    :class="`sc-avatar--${shape}`"
    :style="rootStyle"
    :role="alt ? 'img' : undefined"
    :aria-label="alt || undefined"
  >
    <ScThumbnail
      v-if="hasSrc && !failed"
      class="sc-avatar__image"
      :src="src"
      :fallback="fallback"
      :alt="alt"
      :loading="loading"
      :show-loading="showLoading"
      @load="emit('load', $event)"
      @error="emit('error')"
      @state-change="onStateChange"
    />
    <span v-else class="sc-avatar__fallback" aria-hidden="true">
      <span v-if="initial" class="sc-avatar__initial">{{ initial }}</span>
      <ScIcon v-else :name="icon" :size="iconSize" />
    </span>
  </span>
</template>

<style scoped>
.sc-avatar {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: var(--sc-avatar-size, 40px);
  height: var(--sc-avatar-size, 40px);
  overflow: hidden;
  vertical-align: middle;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-size: calc(var(--sc-avatar-size, 40px) * 0.42);
  font-weight: 700;
  line-height: 1;
}

.sc-avatar--circle {
  border-radius: 50%;
}

.sc-avatar--rounded {
  border-radius: var(--sc-radius-md);
}

.sc-avatar__image {
  width: 100%;
  height: 100%;
}

.sc-avatar__fallback {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 100%;
}

.sc-avatar__initial {
  user-select: none;
}
</style>
