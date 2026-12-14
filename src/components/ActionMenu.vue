<script setup>
import ScButton from "@/components/ScButton.vue";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useBackHandler } from "@/composables/useBackHandler";

defineProps({
  label: { type: String, required: true },
  items: { type: Array, required: true },
  disabled: { type: Boolean, default: false },
});
const emit = defineEmits(["select"]);
const open = ref(false);
const root = ref(null);
useBackHandler(open, () => {
  open.value = false;
});

function choose(item) {
  if (item.disabled) return;
  open.value = false;
  emit("select", item.key);
}

function onDocumentClick(event) {
  if (open.value && root.value && !root.value.contains(event.target)) open.value = false;
}

function onKeydown(event) {
  if (event.key === "Escape") open.value = false;
}

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onKeydown);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div ref="root" class="action-menu">
    <ScButton :disabled="disabled" aria-haspopup="menu" :aria-expanded="open" @click="open = !open">
      {{ label }}<span class="menu-caret" aria-hidden="true"></span>
    </ScButton>
    <div v-if="open" class="action-menu-pop" role="menu">
      <button v-for="item in items" :key="item.key" type="button" role="menuitem" :disabled="item.disabled" @click="choose(item)">
        {{ $t(item.label) }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.action-menu {
  position: relative;
}

.menu-caret {
  width: 0;
  height: 0;
  margin-left: 6px;
  border-top: 4px solid currentColor;
  border-right: 4px solid transparent;
  border-left: 4px solid transparent;
}

.action-menu-pop {
  position: absolute;
  z-index: 30;
  top: calc(100% + 6px);
  left: 0;
  min-width: 180px;
  padding: 4px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  box-shadow: 0 10px 28px rgb(0 0 0 / 18%);
}

.action-menu-pop button {
  display: block;
  width: 100%;
  padding: 8px 10px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--text);
  text-align: left;
}

.action-menu-pop button:hover:not(:disabled) {
  background: var(--hover);
}

.action-menu-pop button:disabled {
  color: var(--muted);
  cursor: not-allowed;
  opacity: 0.55;
}
</style>
