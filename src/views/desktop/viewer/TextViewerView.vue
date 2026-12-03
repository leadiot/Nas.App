/**
 * 文本查看器
 * 传入 text/src 时作为嵌入式查看器；作为页面打开（搜索结果/最近更新）时
 * 从全局预览请求读取文件（本地读路径，远端按 resId 经 Rust 代理取内容）。
 */
<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import PageShell from "@/components/PageShell.vue";
import { remoteText, textRead } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { previewFile, previewRequest } from "@/views/common/filePreview";

const props = defineProps({
  // 直接展示的文本内容
  text: {
    type: String,
    default: "",
  },
  // 文件路径或 http(s) 地址
  src: {
    type: String,
    default: "",
  },
  name: {
    type: String,
    default: "",
  },
});

const MIN_FONT = 11;
const MAX_FONT = 24;

const embedded = computed(() => Boolean(props.text) || Boolean(props.src));

// 页面方式打开时的预览状态：页签复用靠 token 判断是否换成了另一个文件。
const previewing = ref(false);
const previewName = ref("");
let lastToken = -1;

const pathInput = ref("");
const filePath = ref("");
const fileName = ref("");
const fileText = ref("");
const fileSize = ref(0);
const loading = ref(false);
const error = ref("");
const notice = ref("");
const toastMode = usePageToast({ error, notice });
const wrap = ref(true);
const fontSize = ref(13);

const content = computed(() => (props.text ? props.text : fileText.value));
const title = computed(() => (props.text ? props.name : fileName.value || props.name));
const canReload = computed(() => Boolean(props.src) || Boolean(filePath.value));

const chars = computed(() => content.value.length);
const compact = computed(() => content.value.replace(/\s/g, "").length);
const lines = computed(() =>
  content.value ? content.value.split(/\r\n|\r|\n/).length : 0,
);

const stats = computed(() => ({
  chars: chars.value,
  lines: lines.value,
  compact: compact.value,
  size: formatSize(props.text ? new Blob([props.text]).size : fileSize.value),
}));

let noticeTimer = 0;

function formatSize(value) {
  const size = Number(value ?? 0);
  if (!size) {
    return "0 B";
  }

  const units = ["B", "KB", "MB", "GB"];
  let result = size;
  let index = 0;
  while (result >= 1024 && index < units.length - 1) {
    result /= 1024;
    index += 1;
  }

  return `${result.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

function baseName(path) {
  return String(path ?? "").split(/[\\/]/).pop() ?? "";
}

function flash(message) {
  notice.value = message;
  window.clearTimeout(noticeTimer);
  noticeTimer = window.setTimeout(() => {
    notice.value = "";
  }, 2000);
}

async function load(target) {
  const value = String(target ?? "").trim();
  if (!value) {
    error.value = t("tools.textviewer.needPath");
    return;
  }
  if (loading.value) {
    return;
  }

  loading.value = true;
  error.value = "";
  notice.value = "";

  try {
    if (/^https?:/i.test(value)) {
      const response = await fetch(value);
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      const text = await response.text();
      filePath.value = value;
      fileName.value = baseName(value);
      fileText.value = text;
      fileSize.value = new Blob([text]).size;
    } else {
      const file = await textRead(value);
      filePath.value = file.path;
      fileName.value = baseName(file.path);
      fileText.value = file.content;
      fileSize.value = Number(file.size ?? 0);
    }

    if (!embedded.value) {
      pathInput.value = filePath.value;
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

function openPath() {
  load(pathInput.value);
}

// 页面方式打开：从全局预览请求加载文本，本地读路径、远端按 resId 取内容。
async function loadPreview() {
  const request = previewRequest();
  if (request.kind !== "text" || request.token === lastToken) {
    return;
  }
  lastToken = request.token;
  previewing.value = true;
  previewName.value = request.name || baseName(request.path);
  loading.value = true;
  error.value = "";
  try {
    if (request.local && request.path) {
      const file = await textRead(request.path);
      filePath.value = file.path;
      fileName.value = baseName(file.path);
      fileText.value = file.content;
      fileSize.value = Number(file.size ?? 0);
    } else {
      const value = (await remoteText(String(request.resId))) || "";
      filePath.value = "";
      fileName.value = previewName.value;
      fileText.value = value;
      fileSize.value = new Blob([value]).size;
    }
  } catch (e) {
    error.value = errorText(e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => previewFile.token,
  () => {
    if (!props.text && !props.src) {
      loadPreview();
    }
  },
  { immediate: true },
);

function reload() {
  load(props.src || filePath.value);
}

function adjustFont(delta) {
  fontSize.value = Math.min(MAX_FONT, Math.max(MIN_FONT, fontSize.value + delta));
}

async function copyAll() {
  if (!content.value) {
    return;
  }

  try {
    await navigator.clipboard.writeText(content.value);
    flash(t("tools.textviewer.copied"));
  } catch (e) {
    error.value = errorText(e);
  }
}

watch(
  () => [props.text, props.src],
  () => {
    if (!props.text && props.src) {
      load(props.src);
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  window.clearTimeout(noticeTimer);
});
</script>

<template>
  <component :is="embedded ? 'div' : PageShell"
    :title="embedded ? undefined : previewing ? previewName || $t('menu.filePreview') : $t('tools.textviewer.title')"
    :description="embedded || previewing ? undefined : $t('tools.textviewer.description')" :fill="!embedded"
    :class="embedded ? 'text-viewer' : 'text-viewer-page'">
    <div v-if="!embedded && !previewing" class="path-row">
      <input v-model="pathInput" class="input path-input" :placeholder="$t('tools.textviewer.pathPlaceholder')"
        @keyup.enter="openPath" />
      <button type="button" class="btn" :disabled="loading" @click="openPath">
        {{ $t("common.open") }}
      </button>
      <button type="button" class="btn" :disabled="loading || !canReload" @click="reload">
        {{ $t("common.refresh") }}
      </button>
    </div>

    <div v-if="!toastMode && error" class="notice">{{ error }}</div>
    <div v-else-if="!toastMode && notice" class="notice">{{ notice }}</div>

    <div class="viewer">
      <div class="viewer-bar">
        <span class="viewer-name" :title="title">{{ title }}</span>
        <div class="viewer-actions">
          <label class="checkbox">
            <input v-model="wrap" type="checkbox" />
            {{ $t("tools.textviewer.wrap") }}
          </label>
          <button type="button" class="btn" :disabled="fontSize <= MIN_FONT" :title="$t('tools.textviewer.zoomOut')"
            @click="adjustFont(-1)">
            A-
          </button>
          <button type="button" class="btn" :disabled="fontSize >= MAX_FONT" :title="$t('tools.textviewer.zoomIn')"
            @click="adjustFont(1)">
            A+
          </button>
          <button type="button" class="btn" :disabled="!content" @click="copyAll">
            {{ $t("tools.textviewer.copy") }}
          </button>
        </div>
      </div>

      <pre v-if="content" class="viewer-body" :class="{ nowrap: !wrap }"
        :style="{ fontSize: `${fontSize}px` }">{{ content }}</pre>
      <div v-else class="viewer-empty">{{ $t("tools.textviewer.empty") }}</div>

      <div class="viewer-status">
        <span>{{ $t("tools.textviewer.stats", stats) }}</span>
        <span v-if="loading">{{ $t("common.loading") }}</span>
      </div>
    </div>
  </component>
</template>

<style scoped>
.text-viewer {
  display: flex;
  flex-direction: column;
  gap: 12px;
  height: 100%;
  min-height: 0;
}

.viewer {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-height: 200px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
}

.viewer-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--border);
  flex-wrap: wrap;
}

.viewer-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.viewer-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.viewer-body {
  flex: 1;
  min-height: 0;
  margin: 0;
  padding: 14px 16px;
  overflow: auto;
  color: var(--text);
  font-family: Consolas, "Courier New", monospace;
  line-height: 1.7;
  white-space: pre-wrap;
  word-break: break-word;
  user-select: text;
}

.viewer-body.nowrap {
  white-space: pre;
  word-break: normal;
}

.viewer-empty {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-height: 0;
  color: var(--muted);
  font-size: 13px;
}

.viewer-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 16px;
  border-top: 1px solid var(--border);
  color: var(--muted);
  font-size: 12px;
}
</style>
