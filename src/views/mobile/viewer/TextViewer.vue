<!--
 * 移动端文本查看器：对齐 Nas.Android TextEditorActivity。
 * 只读浏览 + 本地文件编辑/保存/取消，远端文件只读；与桌面文本查看器完全分离，
 * 打开参数仅来自 common/filePreview 单例，不导入任何 desktop 组件。
-->
<script setup>
import { computed, nextTick, onActivated, onBeforeUnmount, onDeactivated, ref, watch } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { textRead, textWrite } from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { goBack } from "@/mobileNav";
import { errorText } from "@/utils/format";
import { previewFile } from "@/views/common/filePreview";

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

// 原生用 currentPath 区分本地/远端；这里由打开方显式给出，避免远端 path 非空时误判可编辑。
const isLocal = computed(() => Boolean(previewFile.local) && Boolean(previewFile.path));
const title = computed(() => {
  const name = previewFile.name || t("menu.textviewer");
  return editing.value ? `${t("viewer.editMode")} - ${name}` : name;
});

const statText = computed(() => (editing.value ? draft.value : text.value));
const bodyText = computed(() => {
  if (editing.value) {
    return draft.value;
  }
  return loading.value && !statText.value ? t("viewer.loading") : statText.value;
});
const charCount = computed(() => statText.value.length);
const lineCount = computed(() => {
  const value = statText.value.replace(/\r\n|\r/g, "\n").replace(/\n$/, "");
  return value ? value.split("\n").length : 0;
});
const summary = computed(() =>
  isLocal.value
    ? t("viewer.summaryLines", { lines: lineCount.value, chars: charCount.value })
    : t("viewer.summaryChars", { chars: charCount.value }),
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

  if (previewFile.content) {
    applyContent(previewFile.content);
    return;
  }
  if (!previewFile.path) {
    applyContent("");
    error.value = t("viewer.pathEmpty");
    return;
  }

  loading.value = true;
  try {
    const file = await textRead(previewFile.path);
    applyContent(file?.content ?? "");
  } catch (e) {
    applyContent("");
    error.value = `${t("viewer.readFailed", { path: previewFile.path })}（${errorText(e)}）`;
  } finally {
    loading.value = false;
  }
}

async function startEdit() {
  if (editing.value || busy.value) {
    return;
  }
  if (!previewFile.local) {
    error.value = t("viewer.remoteNotEditable");
    return;
  }
  if (!previewFile.path) {
    error.value = t("viewer.fileReadonly");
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
  notice.value = t("viewer.editCancelled");
}

async function saveEdit() {
  if (!editing.value || busy.value) {
    return;
  }
  busy.value = true;
  try {
    const next = draft.value;
    await textWrite(previewFile.path, next);
    text.value = next;
    original.value = next;
    editing.value = false;
    notice.value = t("viewer.saveSuccess");
  } catch (e) {
    error.value = `${t("viewer.saveFailed")}：${errorText(e)}`;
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

watch(() => previewFile.token, load, { immediate: true });
onActivated(() => window.addEventListener("keydown", onKeydown, true));
onDeactivated(() => window.removeEventListener("keydown", onKeydown, true));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown, true));
</script>

<template>
  <div class="tv-page">
    <header class="tv-bar">
      <button type="button" class="tv-back" :aria-label="$t('common.back')" @click="onBack">
        <AppIcon name="arrow-back" />
      </button>
      <span class="tv-title" :title="title">{{ title }}</span>
      <div class="tv-actions">
        <template v-if="editing">
          <button type="button" class="tv-action" :disabled="busy" @click="saveEdit">
            <AppIcon name="check" />
            <span>{{ $t("common.save") }}</span>
          </button>
          <button type="button" class="tv-action" @click="cancelEdit">
            <AppIcon name="close" />
            <span>{{ $t("common.cancel") }}</span>
          </button>
        </template>
        <button v-else-if="isLocal" type="button" class="tv-action" @click="startEdit">
          <AppIcon name="edit" />
          <span>{{ $t("common.edit") }}</span>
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
  background: #ffffff;
}

.tv-bar {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) 8px 0;
  background: var(--brand);
  color: #ffffff;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.16);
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
  background: #ffffff;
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
  background: #ffffff;
  color: #000000;
  font-family: inherit;
  font-size: 16px;
  line-height: 1.2;
  white-space: pre-wrap;
  overflow-wrap: break-word;
  tab-size: 4;
}

.tv-input {
  resize: none;
}

.tv-info {
  flex: none;
  padding: 16px 16px calc(16px + var(--inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--panel);
  color: var(--text-soft);
  font-size: 14px;
  text-align: center;
}
</style>
