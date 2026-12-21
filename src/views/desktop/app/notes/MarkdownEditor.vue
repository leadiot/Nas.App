<!--
  Markdown 便签编辑器（types = 3）。
  源码编辑 + 工具栏 + 只读预览切换，内容始终以 Markdown 源码保存。
-->
<script setup>
import { computed, nextTick, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { prefixLines, renderMarkdown, wrapSelection } from "@/utils/markdown";

const props = defineProps({
  modelValue: { type: String, default: "" },
  placeholder: { type: String, default: "" },
});

const emit = defineEmits(["update:modelValue"]);

const el = ref(null);
const previewMode = ref(false);
const rendered = computed(() => renderMarkdown(props.modelValue));

/** 回写内容并把光标/选区恢复到编辑后的位置。 */
function applyEdit(result) {
  emit("update:modelValue", result.value);
  nextTick(() => {
    const target = el.value;
    if (!target) {
      return;
    }
    target.focus();
    target.setSelectionRange(result.start, result.end);
  });
}

function wrapInline(before, after) {
  const target = el.value;
  if (!target) {
    return;
  }
  applyEdit(wrapSelection(props.modelValue, target.selectionStart, target.selectionEnd, before, after));
}

function prefixLine(prefix) {
  const target = el.value;
  if (!target) {
    return;
  }
  applyEdit(prefixLines(props.modelValue, target.selectionStart, target.selectionEnd, prefix));
}

function onInput(event) {
  emit("update:modelValue", event.target.value);
}
</script>

<template>
  <div class="md-wrap">
    <div class="note-toolbar">
      <button type="button" class="md-btn" :title="$t('app.notes.mdBold')" @click="wrapInline('**', '**')">
        <ScIcon name="format-bold" />
      </button>
      <button type="button" class="md-btn" :title="$t('common.format.italic')" @click="wrapInline('*', '*')">
        <ScIcon name="format-italic" />
      </button>
      <button type="button" class="md-btn" :title="$t('common.format.strikethrough')" @click="wrapInline('~~', '~~')">
        <ScIcon name="format-strike-through" />
      </button>
      <span class="note-toolbar-sep"></span>
      <button type="button" class="md-btn" :title="$t('app.notes.mdHeading')" @click="prefixLine('# ')">
        <ScIcon name="format-title" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.mdQuote')" @click="prefixLine('> ')">
        <ScIcon name="format-quote" />
      </button>
      <span class="note-toolbar-sep"></span>
      <button type="button" class="md-btn" :title="$t('app.notes.mdList')" @click="prefixLine('- ')">
        <ScIcon name="format-list-bulleted" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.mdOrdered')" @click="prefixLine('1. ')">
        <ScIcon name="format-list-numbered" />
      </button>
      <span class="note-toolbar-sep"></span>
      <button type="button" class="md-btn" :title="$t('app.notes.mdCode')" @click="wrapInline('`', '`')">
        <ScIcon name="format-code" />
      </button>
      <button type="button" class="md-btn" :title="$t('app.notes.mdLink')" @click="wrapInline('[', '](https://)')">
        <ScIcon name="format-link" />
      </button>
      <span class="md-spacer"></span>
      <button type="button" class="md-btn md-toggle" @click="previewMode = !previewMode">
        {{ previewMode ? $t("common.action.edit") : $t("app.notes.mdPreview") }}
      </button>
    </div>
    <textarea
      v-if="!previewMode"
      ref="el"
      class="note-content"
      :value="modelValue"
      :placeholder="placeholder"
      spellcheck="false"
      @input="onInput"
    ></textarea>
    <div v-else class="md-body note-preview" v-html="rendered"></div>
  </div>
</template>

<style scoped>
.md-wrap {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
}

.md-toggle {
  padding: 0 8px;
}

.note-preview {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 14px 16px;
}
</style>
