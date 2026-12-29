<script setup>
import ScButton from "@/components/ScButton.vue";
import { computed, ref } from "vue";
import ScPage from "@/components/ScPage.vue";
import { textRead, textWrite } from "@/api";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { usePageToast } from "@/composables/useToast";

const path = ref("");
const content = ref("");
const size = ref(0);
const status = ref("");
const error = ref("");
const busy = ref(false);
usePageToast({ error });
const wrap = ref(true);

const charCount = computed(() => content.value.length);
const lineCount = computed(() => (content.value ? content.value.split("\n").length : 1));

function formatSize(value) {
  const sizeValue = Number(value ?? 0);
  if (!sizeValue) {
    return "0 B";
  }

  const units = ["B", "KB", "MB", "GB"];
  let result = sizeValue;
  let index = 0;
  while (result >= 1024 && index < units.length - 1) {
    result /= 1024;
    index += 1;
  }

  return `${result.toFixed(index === 0 ? 0 : 1)} ${units[index]}`;
}

async function openFile() {
  if (busy.value) {
    return;
  }

  const target = path.value.trim();
  if (!target) {
    error.value = t("addons.textpad.needOpenPath");
    return;
  }

  busy.value = true;
  error.value = "";
  status.value = "";

  try {
    const file = await textRead(target);
    path.value = file.path;
    content.value = file.content;
    size.value = file.size;
    status.value = "addons.textpad.opened";
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function saveFile() {
  if (busy.value) {
    return;
  }

  const target = path.value.trim();
  if (!target) {
    error.value = t("addons.textpad.needSavePath");
    return;
  }

  busy.value = true;
  error.value = "";
  status.value = "common.state.saving";

  try {
    const file = await textWrite(target, content.value);
    path.value = file.path;
    size.value = file.size;
    status.value = "common.state.saved";
  } catch (e) {
    status.value = "";
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <ScPage :title="$t('menu.app.textpad')" :description="$t('addons.textpad.description')">
    <template #actions>
      <ScButton type="primary" :disabled="busy" :loading="busy" :aria-busy="busy" @click="saveFile">{{ $t("common.action.save") }}</ScButton>
      <ScButton :disabled="busy" @click="openFile">{{ $t("common.action.open") }}</ScButton>
    </template>

    <div class="path-row">
      <input
        v-model="path"
        class="input path-input"
        :placeholder="$t('addons.textpad.pathPlaceholder')"
        @keyup.enter="openFile"
      />
      <ScButton :disabled="busy" @click="openFile">{{ $t("addons.textpad.read") }}</ScButton>
    </div>

    <div class="editor" tabindex="-1" @keydown.ctrl.s.prevent="saveFile" @keydown.ctrl.o.prevent="openFile">
      <textarea
        v-model="content"
        class="editor-area"
        :class="{ nowrap: !wrap }"
        :placeholder="$t('addons.textpad.contentPlaceholder')"
        spellcheck="false"
      />
      <div class="editor-status">
        <span>{{ $t("addons.textpad.stats", { chars: charCount, lines: lineCount, size: formatSize(size) }) }}</span>
        <span class="editor-status-right">
          <label class="checkbox">
            <input v-model="wrap" type="checkbox" />
            {{ $t("common.option.wordWrap") }}
          </label>
          <span v-if="status" class="editor-state">{{ $t(status) }}</span>
          <span class="editor-hint">{{ $t("addons.textpad.shortcuts") }}</span>
        </span>
      </div>
    </div>
  </ScPage>
</template>

<style scoped>

.editor {
  display: flex;
  flex-direction: column;
  height: calc(100vh - 250px);
  min-height: 360px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  overflow: hidden;
  outline: none;
}

.editor-area {
  flex: 1;
  min-height: 0;
  padding: 14px 16px;
  border: none;
  background: transparent;
  color: var(--text);
  font-family: Consolas, "Courier New", monospace;
  font-size: 13px;
  line-height: 1.7;
  outline: none;
  resize: none;
  white-space: pre-wrap;
  word-break: break-all;
}

.editor-area.nowrap {
  white-space: pre;
  word-break: normal;
  overflow: auto;
}

.editor-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 16px;
  border-top: 1px solid var(--border);
  font-size: 12px;
  color: var(--muted);
}

.editor-status-right {
  display: flex;
  align-items: center;
  gap: 12px;
}

.editor-state {
  color: var(--sc-primary);
}

.editor-hint {
  color: var(--muted);
}
</style>
