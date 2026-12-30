<!--
  HTML 富文本编辑器（便签 types = 2）。
  基于 contenteditable + document.execCommand：
  字号、加粗/斜体/下划线/删除线、文字/背景色、对齐、列表、撤销重做、清除格式。
  粘贴统一过滤为纯文本，避免外部样式污染；内容以 innerHTML 原样存储。
-->
<script setup>
import { onMounted, ref, watch } from "vue";
import ScColorPicker from "@/components/ScColorPicker.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScSelect from "@/components/ScSelect.vue";

const props = defineProps({
  modelValue: { type: String, default: "" },
  placeholder: { type: String, default: "" },
});

const emit = defineEmits(["update:modelValue"]);

const FONT_SIZES = [12, 13, 14, 16, 18, 20, 24, 28, 32, 36, 48];

const editorEl = ref(null);
const textColor = ref("#333333");
const bgColor = ref("#fff59d");
const savedRange = ref(null);

/** 把 DOM 内容同步给父组件。 */
function syncFromDom() {
  if (editorEl.value) {
    emit("update:modelValue", editorEl.value.innerHTML);
  }
}

function focusEditor() {
  editorEl.value?.focus();
}

/** 执行命令前先聚焦，确保作用在当前编辑器选区上。 */
function exec(command, value = null) {
  focusEditor();
  document.execCommand(command, false, value);
  syncFromDom();
}

/** 颜色选择器 / 字号下拉会抢走焦点，打开前先保存选区。 */
function saveRange() {
  const selection = window.getSelection();
  if (selection && selection.rangeCount > 0) {
    const range = selection.getRangeAt(0);
    // 仅保存落在编辑器内的选区
    if (editorEl.value && editorEl.value.contains(range.commonAncestorContainer)) {
      savedRange.value = range.cloneRange();
    }
  }
}

function restoreRange() {
  if (savedRange.value) {
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(savedRange.value);
  }
}

function applyColor(kind, value) {
  if (!savedRange.value) {
    return;
  }
  focusEditor();
  restoreRange();
  const command = kind === "foreground" ? "foreColor" : "hiliteColor";
  document.execCommand(command, false, value);
  savedRange.value = null;
  syncFromDom();
}

function onFontSizeChange(event) {
  const size = Number(event.target.value);
  if (!size) {
    return;
  }
  if (savedRange.value) {
    focusEditor();
    restoreRange();
    const span = document.createElement("span");
    span.style.fontSize = `${size}px`;
    span.appendChild(savedRange.value.extractContents());
    savedRange.value.insertNode(span);
    savedRange.value = null;
    syncFromDom();
  }
  // 复位为占位项，便于再次选择同一字号
  event.target.value = "";
}

/** 粘贴仅取纯文本，阻止富文本/外部样式混入。 */
function onPaste(event) {
  event.preventDefault();
  const text = (event.clipboardData || window.clipboardData).getData("text/plain");
  document.execCommand("insertText", false, text);
}

// 外部内容变化（切换便签）时回填编辑器，避免与用户输入形成回环。
watch(
  () => props.modelValue,
  (value) => {
    if (editorEl.value && editorEl.value.innerHTML !== value) {
      editorEl.value.innerHTML = value ?? "";
    }
  },
);

onMounted(() => {
  if (editorEl.value) {
    editorEl.value.innerHTML = props.modelValue ?? "";
  }
});

defineExpose({ focus: focusEditor });
</script>

<template>
  <div class="rt-wrap">
    <div class="note-toolbar">
      <ScSelect
        class="md-btn rt-select"
        :title="$t('app.notes.rtFontSize')"
        @mousedown="saveRange"
        @change="onFontSizeChange"
      >
        <option value="">{{ $t("app.notes.rtFontSize") }}</option>
        <option v-for="size in FONT_SIZES" :key="size" :value="size">{{ size }}px</option>
      </ScSelect>
      <span class="note-toolbar-sep"></span>
      <button type="button" class="md-btn" :title="$t('app.notes.rtBold')" @mousedown.prevent="exec('bold')">
        <ScIcon name="format_bold" />
      </button>
      <button type="button" class="md-btn" :title="$t('common.format.italic')" @mousedown.prevent="exec('italic')">
        <ScIcon name="format_italic" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.rtUnderline')" @mousedown.prevent="exec('underline')">
        <ScIcon name="format_underlined" />
      </button>
      <button type="button" class="md-btn" :title="$t('common.format.strikethrough')" @mousedown.prevent="exec('strikeThrough')">
        <ScIcon name="format_strikethrough" />
      </button>
      <span class="note-toolbar-sep"></span>
      <div class="md-btn rt-color" :title="$t('app.notes.rtForeColor')" @mousedown="saveRange">
        <ScColorPicker
          v-model="textColor"
          :show-hex="false"
          :aria-label="$t('app.notes.rtForeColor')"
          @change="applyColor('foreground', $event)"
        >
          <template #trigger="{ color }">
            <span class="rt-color-text">A</span>
            <span class="rt-color-bar" :style="{ background: color }"></span>
          </template>
        </ScColorPicker>
      </div>
      <div class="md-btn rt-color" :title="$t('app.notes.rtBgColor')" @mousedown="saveRange">
        <ScColorPicker
          v-model="bgColor"
          :show-hex="false"
          :aria-label="$t('app.notes.rtBgColor')"
          @change="applyColor('background', $event)"
        >
          <template #trigger="{ color }">
            <span class="rt-color-fill" :style="{ background: color }"></span>
          </template>
        </ScColorPicker>
      </div>
      <span class="note-toolbar-sep"></span>
      <button
        type="button"
        class="md-btn"
        :title="$t('app.notes.rtAlignLeft')"
        @mousedown.prevent="exec('justifyLeft')"
      >
        <ScIcon name="format_align_left" />
      </button>
      <button
        type="button"
        class="md-btn"
        :title="$t('app.notes.rtAlignCenter')"
        @mousedown.prevent="exec('justifyCenter')"
      >
        <ScIcon name="format_align_center" />
      </button>
      <button
        type="button"
        class="md-btn"
        :title="$t('app.notes.rtAlignRight')"
        @mousedown.prevent="exec('justifyRight')"
      >
        <ScIcon name="format_align_right" />
      </button>
      <span class="note-toolbar-sep"></span>
      <button
        type="button"
        class="md-btn"
        :title="$t('app.notes.rtUl')"
        @mousedown.prevent="exec('insertUnorderedList')"
      >
        <ScIcon name="format_list_bulleted" />
      </button>
      <button
        type="button"
        class="md-btn"
        :title="$t('app.notes.rtOl')"
        @mousedown.prevent="exec('insertOrderedList')"
      >
        <ScIcon name="format_list_numbered" />
      </button>
      <span class="note-toolbar-sep"></span>
      <button type="button" class="md-btn" :title="$t('app.notes.rtUndo')" @mousedown.prevent="exec('undo')">
        <ScIcon name="undo" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.rtRedo')" @mousedown.prevent="exec('redo')">
        <ScIcon name="redo" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.rtClear')" @mousedown.prevent="exec('removeFormat')">
        <ScIcon name="format_clear" />
      </button>
    </div>
    <div
      ref="editorEl"
      class="note-content rt-editor"
      contenteditable="true"
      spellcheck="false"
      :data-placeholder="placeholder"
      @input="syncFromDom"
      @paste="onPaste"
    ></div>
  </div>
</template>

<style scoped>
.rt-wrap {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
}

/* 字号下拉：保留表单外观，与图标按钮区分 */
.rt-select {
  display: inline-block;
  height: 26px;
  width: 82px;
  border: 1px solid var(--sc-outline);
  background: var(--sc-surface);
  cursor: pointer;
}

.rt-color {
  position: relative;
  padding: 0;
  cursor: pointer;
}

/*
 * ScColorPicker 以 trigger 插槽承接外观：让组件内部的透明原生取色层铺满整个
 * 26px 工具栏按钮，点击 / 键盘行为与原原生 input[type=color] 一致。
 */
.rt-color :deep(.sc-color-picker) {
  gap: 0;
}

.rt-color :deep(.sc-color-picker__swatch) {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
  /* @compat[webview83] flex gap polyfill 需跨规则识别 flex 容器 */
  display: flex;
  flex-direction: column;
  gap: 1px;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.rt-color-text {
  height: 12px;
  font-size: 12px;
  font-weight: 600;
  line-height: 12px;
}

.rt-color-bar {
  width: 16px;
  height: 3px;
  border-radius: 2px;
}

.rt-color-fill {
  width: 14px;
  height: 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 3px;
}

/* 富文本正文：基础样式复用全局 .note-content，这里只补排版相关 */
.rt-editor {
  display: block;
  overflow-y: auto;
  white-space: pre-wrap;
  word-break: break-word;
}

.rt-editor:empty::before {
  content: attr(data-placeholder);
  color: var(--sc-on-surface-hint);
  pointer-events: none;
}

.rt-editor :deep(p) {
  margin: 0 0 0.5em;
}

.rt-editor :deep(ul),
.rt-editor :deep(ol) {
  margin: 0.2em 0;
  padding-left: 1.6em;
}
</style>
