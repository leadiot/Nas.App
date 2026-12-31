<!--
 * ScThumbnail —— sc 体系图片缩略图，统一默认图 / 加载中 / 加载失败状态。
 * 状态机：main → fallback（主图失败且提供 fallback）→ failed（均无可用地址）；
 * src / fallback 变化时自动重置，避免列表刷新后卡在旧失败态。
 * 根容器承载尺寸、圆角与颜色（class / style 透传），内部 <img> 绝对填满；
 * 缩略图网格默认不显示加载占位以避免批量闪烁，单图场景可开 showLoading。
 -->
<script setup>
import { computed, ref, watch } from "vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  src: { type: String, default: "" },
  /** 主图加载失败后的备用地址（如 PhotoGrid 的 fallbackUrl） */
  fallback: { type: String, default: "" },
  alt: { type: String, default: "" },
  fit: { type: String, default: "cover" },
  /** 原生 loading 属性：lazy | eager */
  loading: { type: String, default: "lazy" },
  /** 默认图 / 失败占位图标 */
  defaultIcon: { type: String, default: "image" },
  placeholderSize: { type: [Number, String], default: 24 },
  /** 加载中是否显示旋转指示器（缩略图网格默认关闭，单图可开启） */
  showLoading: { type: Boolean, default: false },
});

const emit = defineEmits(["load", "error", "state-change"]);

const stage = ref("main"); // main | fallback | failed
const loaded = ref(false);

watch(
  () => `${props.src}|${props.fallback}`,
  () => {
    stage.value = "main";
    loaded.value = false;
    if (props.src || props.fallback) {
      emit("state-change", "loading");
    }
  },
);

const currentSrc = computed(() => {
  if (stage.value === "failed") return "";
  return stage.value === "fallback" ? props.fallback : props.src;
});
const isLoading = computed(() => Boolean(currentSrc.value) && !loaded.value);
const isError = computed(() => stage.value === "failed" || (!props.src && !props.fallback));
const showPlaceholder = computed(() => !currentSrc.value || (props.showLoading && isLoading.value));

function onLoad() {
  loaded.value = true;
  emit("load", currentSrc.value);
  emit("state-change", "loaded");
}

function onError() {
  loaded.value = false;
  if (stage.value === "main" && props.fallback && props.fallback !== props.src) {
    stage.value = "fallback";
    emit("state-change", "fallback");
    return;
  }
  stage.value = "failed";
  emit("error");
  emit("state-change", "error");
}
</script>

<template>
  <span class="sc-thumbnail" :class="{ 'is-error': isError, 'is-loading': showLoading && isLoading }">
    <img
      v-if="currentSrc"
      class="sc-thumbnail__img"
      :src="currentSrc"
      :alt="alt"
      :loading="loading"
      :style="{ objectFit: fit }"
      @load="onLoad"
      @error="onError"
    />
    <span v-if="showPlaceholder" class="sc-thumbnail__placeholder" aria-hidden="true">
      <span v-if="showLoading && isLoading" class="sc-thumbnail__spinner" />
      <ScIcon v-else :name="defaultIcon" :size="placeholderSize" />
    </span>
  </span>
</template>

<style scoped>
.sc-thumbnail {
  position: relative;
  display: block;
  width: 100%;
  height: 100%;
  overflow: hidden;
  color: var(--sc-on-surface-hint);
}

.sc-thumbnail__img {
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
}

/* 加载中只隐藏视觉，不销毁 img，确保 @load / @error 仍会触发 */
.sc-thumbnail.is-loading .sc-thumbnail__img {
  opacity: 0;
}

.sc-thumbnail__placeholder {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: inherit;
}

.sc-thumbnail__spinner {
  width: 20px;
  height: 20px;
  border: 2px solid var(--sc-outline);
  border-top-color: var(--sc-primary);
  border-radius: 50%;
  animation: sc-thumbnail-spin 0.8s linear infinite;
}

@keyframes sc-thumbnail-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
