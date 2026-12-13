<!--
  纯文本便签编辑器（types = 1）。
  无格式工具栏，正文按原样保存，保留换行与缩进。
-->
<script setup>
import { ref } from "vue";

defineProps({
  modelValue: { type: String, default: "" },
  placeholder: { type: String, default: "" },
});

const emit = defineEmits(["update:modelValue"]);

const el = ref(null);

function onInput(event) {
  emit("update:modelValue", event.target.value);
}

function focus() {
  el.value?.focus();
}

defineExpose({ focus });
</script>

<template>
  <textarea
    ref="el"
    class="note-content"
    :value="modelValue"
    :placeholder="placeholder"
    spellcheck="false"
    @input="onInput"
  ></textarea>
</template>
