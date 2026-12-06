<!-- 应用包顶栏溢出菜单：对应原生 menu_app_* 的 showAsAction="never" 项。 -->
<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";

defineProps({
  items: { type: Array, default: () => [] },
});
const emit = defineEmits(["action"]);

const open = ref(false);
useBackHandler(open, () => {
  open.value = false;
});

function onDocumentClick(event) {
  if (!event.target.closest?.(".ap-menu")) {
    open.value = false;
  }
}

onMounted(() => document.addEventListener("click", onDocumentClick));
onBeforeUnmount(() => document.removeEventListener("click", onDocumentClick));
</script>

<template>
  <span class="ap-menu" @click.stop>
    <button type="button" class="appbar-btn" aria-label="more" @click="open = !open">
      <AppIcon name="more" />
    </button>
    <div v-if="open" class="ap-menu-pop">
      <button
        v-for="item in items"
        :key="item.key"
        type="button"
        @click="open = false; emit('action', item.key)"
      >
        {{ item.label }}
      </button>
    </div>
  </span>
</template>
