<!--
 * 移动端文本查看器：对齐 Nas.Android TextEditorActivity。
 * 只读浏览 + 本地文件编辑/保存/取消，远端文件只读；与桌面文本查看器完全分离，
 * 打开参数仅来自 common/filePreview 单例，不导入任何 desktop 组件。
-->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { remoteText, textRead, textWrite } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { errorText } from "@/utils/format";
import { previewRequest } from "@/views/common/filePreview";
import { useBackHandler } from "@/composables/useBackHandler";

const loading = ref(false);
const editing = ref(false);
const busy = ref(false);
const text = ref("");
const draft = ref("");
const original = ref("");
const error = ref("");
const notice = ref("");
const input = ref(null);

usePageToast({ error, notice });

// 系统返回键：编辑模式先取消编辑（保留未保存确认），再由布局退页面
useBackHandler(editing, cancelEdit);

// 激活时的请求快照：KeepAlive 失活期间其它查看器会改写全局预览请求，
// 直接读全局对象会把图片/音频地址当文本加载。
const source = ref({ kind: "", path: "", name: "", resId: "", local: false, token: -1 });

// 原生用 currentPath 区分本地/远端；这里由打开方显式给出，避免远端 path 非空时误判可编辑。
const isLocal = computed(() => source.value.local && Boolean(source.value.path));
const title = computed(() => {
  const name = source.value.name || t("menu.app.textviewer");
  return editing.value ? `${t("viewer.text.editMode")} - ${name}` : name;
});

const statText = computed(() => (editing.value ? draft.value : text.value));
const bodyText = computed(() => {
  if (editing.value) {
    return draft.value;
  }
  return loading.value && !statText.value ? t("viewer.base.loading") : statText.value;
});
const charCount = computed(() => statText.value.length);
const lineCount = computed(() => {
  const value = statText.value.replace(/\r\n|\r/g, "\n").replace(/\n$/, "");
  return value ? value.split("\n").length : 0;
});
const summary = computed(() =>
  isLocal.value
    ? t("viewer.text.summaryLines", { lines: lineCount.value, chars: charCount.value })
    : t("viewer.text.summaryChars", { chars: charCount.value }),
);

function applyContent(value) {
  const content = String(value ?? "");
  text.value = content;
  draft.value = content;
  original.value = content;
}

async function load() {
  editing.value = false;
  error.value = "";
  loading.value = false;

  const current = source.value;
  // 本地文本读路径，远端文本经 Rust 代理按 resId 取内容（WebView 直连有鉴权问题）。
  const localFile = current.local && Boolean(current.path);
  const resId = String(current.resId ?? "");
  if (!localFile && !resId) {
    applyContent("");
    error.value = t("viewer.text.pathEmpty");
    return;
  }

  loading.value = true;
  try {
    let value = "";
    if (localFile) {
      const file = await textRead(current.path);
      if (source.value.token !== current.token) {
        return;
      }
      value = file?.content ?? "";
    } else {
      value = (await remoteText(resId, current.ticket || "")) || "";
      if (source.value.token !== current.token) {
        return;
      }
    }
    applyContent(value);
  } catch (e) {
    if (source.value.token !== current.token) {
      return;
    }
    applyContent("");
    error.value = `${t("viewer.text.readFailed", { path: current.name || current.path || resId })}（${errorText(e)}）`;
  } finally {
    if (source.value.token === current.token) {
      loading.value = false;
    }
  }
}

async function startEdit() {
  if (editing.value || busy.value) {
    return;
  }
  if (!source.value.local) {
    error.value = t("viewer.text.remoteNotEditable");
    return;
  }
  if (!source.value.path) {
    error.value = t("viewer.text.fileReadonly");
    return;
  }
  draft.value = text.value;
  original.value = text.value;
  editing.value = true;
  await nextTick();
  input.value?.focus();
}

function cancelEdit() {
  if (!editing.value) {
    return;
  }
  draft.value = original.value;
  editing.value = false;
  notice.value = t("viewer.text.editCancelled");
}

async function saveEdit() {
  if (!editing.value || busy.value) {
    return;
  }
  busy.value = true;
  try {
    const next = draft.value;
    await textWrite(source.value.path, next);
    text.value = next;
    original.value = next;
    editing.value = false;
    notice.value = t("viewer.text.saveSuccess");
  } catch (e) {
    error.value = `${t("viewer.text.saveFailed")}：${errorText(e)}`;
  } finally {
    busy.value = false;
  }
}

function onBack() {
  // 原生编辑模式按返回先取消编辑，不退出页面。
  if (editing.value) {
    cancelEdit();
    return;
  }
  goBack();
}

function onKeydown(event) {
  // 捕获阶段拦截 Esc，避免 MobileLayout 的沉浸式返回直接退出页面。
  if (event.key === "Escape" && editing.value) {
    event.preventDefault();
    event.stopPropagation();
    cancelEdit();
  }
}

let lastToken = -1;

onActivated(() => {
  window.addEventListener("keydown", onKeydown, true);

  // 只有新打开的文本才重新加载：图片/音频等查看器同样会递增 token，
  // 无条件跟随会把它们的地址当文本读取。
  const request = previewRequest();
  if (request.kind !== "text" || request.token === lastToken) {
    return;
  }
  lastToken = request.token;
  source.value = request;
  load();
});
onDeactivated(() => window.removeEventListener("keydown", onKeydown, true));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown, true));
</script>

<template>
  <div class="tv-page">
    <header class="tv-bar">
      <button type="button" class="tv-back" :aria-label="$t('common.action.back')" @click="onBack">
        <ScIcon name="arrow_back" />
      </button>
      <span class="tv-title" :title="title">{{ title }}</span>
      <div class="tv-actions">
        <template v-if="editing">
          <button type="button" class="tv-action" :disabled="busy" @click="saveEdit">
            <ScIcon name="check" />
            <span>{{ $t("common.action.save") }}</span>
          </button>
          <button type="button" class="tv-action" @click="cancelEdit">
            <ScIcon name="close" />
            <span>{{ $t("common.action.cancel") }}</span>
          </button>
        </template>
        <button v-else-if="isLocal" type="button" class="tv-action" @click="startEdit">
          <ScIcon name="edit" />
          <span>{{ $t("common.action.edit") }}</span>
        </button>
      </div>
    </header>

    <div class="tv-scroll">
      <textarea
        v-if="editing"
        ref="input"
        v-model="draft"
        class="tv-input"
        spellcheck="false"
        autocomplete="off"
      ></textarea>
      <pre v-else class="tv-content">{{ bodyText }}</pre>
    </div>

    <footer class="tv-info">{{ summary }}</footer>
  </div>
</template>

<style scoped>
.tv-page {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background: var(--sc-surface);
}

.tv-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) 8px 0;
  background: var(--sc-primary);
  color: var(--sc-on-primary);
  box-shadow: var(--sc-shadow-sm);
}

.tv-back {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.tv-back:active,
.tv-action:active {
  background: rgba(255, 255, 255, 0.16);
}

.tv-back svg {
  width: 22px;
  height: 22px;
}

.tv-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: #ffffff;
  font-size: 16px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tv-actions {
  display: flex;
  flex: none;
  gap: 2px;
}

.tv-action {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 40px;
  padding: 0 8px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: #ffffff;
  font-size: 14px;
}

.tv-action:disabled {
  opacity: 0.5;
}

.tv-action svg {
  width: 20px;
  height: 20px;
}

.tv-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  -webkit-overflow-scrolling: touch;
  background: var(--sc-surface);
}

.tv-content,
.tv-input {
  display: block;
  width: 100%;
  min-height: 100%;
  margin: 0;
  padding: 16px;
  border: 0;
  outline: none;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-family: inherit;
  font-size: var(--sc-font-lg);
  line-height: 1.6;
  white-space: pre-wrap;
  overflow-wrap: break-word;
  tab-size: 4;
}

.tv-input {
  resize: none;
}

.tv-info {
  flex: none;
  padding: 16px 16px;
  border-top: 1px solid var(--sc-outline);
  background: var(--sc-surface);
  color: var(--sc-on-surface-variant);
  font-size: 14px;
  text-align: center;
}
</style>
