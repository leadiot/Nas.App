/**
 * 视频播放器
 * 传入 src 时作为通用播放器；作为页面打开（搜索结果/最近更新）时从全局预览请求取路径。
 * 顶部区域：文件名靠左，关闭按钮靠右。
 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import ScIcon from "@/components/ScIcon.vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";
import { previewFile } from "@/views/common/filePreview";
import { activeTab, closeTab } from "@/tabs";

const props = defineProps({
  // 视频地址：本地路径或 http/data/blob/file URL
  src: {
    type: String,
    default: "",
  },
  name: {
    type: String,
    default: "",
  },
});

const emit = defineEmits(["close"]);

// 未传 src（页签页面方式打开）时使用全局预览请求，与移动端查看器数据源一致。
const pagePreview = computed(() => (previewFile.kind === "video" ? previewFile : null));
const source = computed(() => props.src || pagePreview.value?.path || "");

const displayName = computed(() => {
  if (props.name) {
    return props.name;
  }
  if (pagePreview.value?.name) {
    return pagePreview.value.name;
  }
  return source.value ? String(source.value).split(/[\\/]/).pop() : "";
});

const playSrc = computed(() => {
  if (!source.value) {
    return "";
  }
  if (/^(https?:|data:|blob:|file:)/i.test(source.value)) {
    return source.value;
  }
  try {
    return convertFileSrc(source.value);
  } catch {
    return source.value;
  }
});

const videoEl = ref(null);
const playFailed = ref(false);

// 切换视频源时清除上一次的失败态，避免新文件仍显示错误占位
watch(playSrc, () => {
  playFailed.value = false;
});

function onVideoError() {
  playFailed.value = true;
}

function retryPlay() {
  playFailed.value = false;
  // 重新加载媒体（保留同一元素，v-show 隐藏时元素仍在 DOM 中）
  videoEl.value?.load();
}

function handleClose() {
  // 嵌入在弹层 / 文档库 / 移动端预览中：交给调用方关闭
  if (props.src) {
    emit("close");
    return;
  }
  // 页签页面模式：关闭当前活动页签
  if (activeTab.value) {
    closeTab(activeTab.value.id);
  }
}
</script>

<template>
  <div v-if="!source" class="viewer-empty-page">
    <p>{{ $t("files.preview.noFile") }}</p>
    <ScButton @click="goTo(PAGE_KEYS.folders)">{{ $t("menu.space.folders") }}</ScButton>
  </div>

  <div v-else class="video-player">
    <div class="vp-top">
      <span class="vp-name" :title="displayName">{{ displayName }}</span>
      <button type="button" class="vp-close" :aria-label="$t('common.action.close')" @click="handleClose">
        <ScIcon name="close" />
      </button>
    </div>

    <div class="vp-stage">
      <video v-show="!playFailed" ref="videoEl" class="video-stage" :src="playSrc" controls autoplay
        @error="onVideoError" />
      <div v-if="playFailed" class="vp-error">
        <ScIcon name="play_arrow" class="vp-error-icon" />
        <p class="vp-error-title">{{ $t("viewer.video.error") }}</p>
        <p class="vp-error-hint">{{ $t("viewer.video.errorHint") }}</p>
        <ScButton type="primary" @click="retryPlay">
          <ScIcon name="refresh" />
          {{ $t("common.action.retry") }}
        </ScButton>
      </div>
    </div>
  </div>
</template>

<style scoped>
.video-player {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 200px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: #11151c;
}

.vp-top {
  display: flex;
  flex: none;
  align-items: center;
  gap: 12px;
  height: 48px;
  padding: 0 10px 0 16px;
  background: rgba(20, 22, 28, 0.9);
}

.vp-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #fff;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.vp-close {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: #e6e9ef;
  cursor: pointer;
}

.vp-close:hover {
  background: rgba(255, 255, 255, 0.12);
}

.vp-close :deep(svg) {
  width: 18px;
  height: 18px;
}

.vp-stage {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
}

.video-stage {
  max-width: 100%;
  max-height: 100%;
}

.vp-error {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 24px;
  text-align: center;
}

.vp-error-icon :deep(svg) {
  width: 40px;
  height: 40px;
  color: #8b95a5;
}

.vp-error-title {
  margin: 0;
  color: #fff;
  font-size: 14px;
  font-weight: 600;
}

.vp-error-hint {
  max-width: 360px;
  margin: 0 0 6px;
  color: #9aa3b2;
  font-size: 12px;
  line-height: 1.6;
}
</style>
