<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";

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
    <button
      type="button"
      class="icon-btn"
      :title="title"
      :aria-label="title"
      @click="$emit('update:open', !open)"
    >
      <svg
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.5"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <rect x="2" y="3" width="12" height="10" rx="1.5" />
        <path d="M6.5 3v10" />
        <path d="M10 3v10" />
      </svg>
    </button>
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
        <label class="column-label">
          <input
            type="checkbox"
            :checked="column.visible"
            :disabled="column.visible && visibleCount <= 1"
            @change="$emit('toggle', column)"
          />
          <span>{{ $t(column.label) }}</span>
        </label>
        <div class="column-actions">
          <button
            type="button"
            class="panel-btn"
            :disabled="index === 0"
            @click="$emit('move', index, -1)"
          >
            ↑
          </button>
          <button
            type="button"
            class="panel-btn"
            :disabled="index === columns.length - 1"
            @click="$emit('move', index, 1)"
          >
            ↓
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
        <button type="button" class="panel-btn" @click="$emit('reset')">
          {{ resetLabel }}
        </button>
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
