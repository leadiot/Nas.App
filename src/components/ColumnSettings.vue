<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScCheckbox from "@/components/ScCheckbox.vue";
import ScIcon from "@/components/ScIcon.vue";

const props = defineProps({
  open: {
    type: Boolean,
    default: false,
  },
  columns: {
    type: Array,
    required: true,
  },
  visibleCount: {
    type: Number,
    required: true,
  },
  title: {
    type: String,
    required: true,
  },
  autoLabel: {
    type: String,
    required: true,
  },
  resetLabel: {
    type: String,
    required: true,
  },
});

const emit = defineEmits(["update:open", "toggle", "move", "width", "reset"]);

const root = ref(null);

// 点击面板外部时收起，避免弹层一直停留在页面上
function onDocumentClick(event) {
  if (props.open && root.value && !root.value.contains(event.target)) {
    emit("update:open", false);
  }
}

onMounted(() => document.addEventListener("click", onDocumentClick));
onBeforeUnmount(() => document.removeEventListener("click", onDocumentClick));
</script>

<template>
  <div ref="root" class="tool-menu">
    <ScButton icon
            :title="title"
      :aria-label="title"
      @click="$emit('update:open', !open)"
    >
      <ScIcon name="view_column" />
    </ScButton>
    <div v-if="open" class="tool-popover column-panel">
      <div class="column-panel-head">
        <span>{{ title }}</span>
        <button
          type="button"
          class="panel-close"
          @click="$emit('update:open', false)"
        >
          ×
        </button>
      </div>
      <div
        v-for="(column, index) in columns"
        :key="column.key"
        class="column-row"
      >
        <span class="column-label">
          <ScCheckbox
            :checked="column.visible"
            :disabled="column.visible && visibleCount <= 1"
            @change="$emit('toggle', column)"
          />
          <span>{{ $t(column.label) }}</span>
        </span>
        <div class="column-actions">
          <button
            type="button"
            class="panel-btn"
            :disabled="index === 0"
            @click="$emit('move', index, -1)"
          >
            <ScIcon name="arrow_upward" />
          </button>
          <button
            type="button"
            class="panel-btn"
            :disabled="index === columns.length - 1"
            @click="$emit('move', index, 1)"
          >
            <ScIcon name="arrow_downward" />
          </button>
          <input
            class="input width-input"
            type="number"
            min="60"
            step="10"
            :value="column.width || ''"
            :placeholder="autoLabel"
            @change="$emit('width', column, $event.target.value)"
          />
        </div>
      </div>
      <div class="column-panel-foot">
        <ScButton class="panel-reset" @click="$emit('reset')">
          {{ resetLabel }}
        </ScButton>
      </div>
    </div>
  </div>
</template>

<style scoped>
.column-panel {
  width: 290px;
  padding: 10px 12px;
}

.column-panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
  font-weight: 600;
}

.panel-close {
  border: 0;
  background: none;
  color: var(--muted);
  font-size: 16px;
  line-height: 1;
  cursor: pointer;
}

.column-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 4px 0;
}

.column-label {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-soft);
}

.column-actions {
  display: flex;
  align-items: center;
  gap: 4px;
}

.panel-btn {
  padding: 2px 8px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  line-height: 1.4;
  cursor: pointer;
}

.panel-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.panel-reset {
  height: 26px;
  padding: 0 8px;
  border-radius: 4px;
  font-size: 12px;
}

.width-input {
  width: 64px;
  padding: 2px 6px;
}

.column-panel-foot {
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border);
  text-align: right;
}
</style>
