<!-- 便签列表面板：供桌面两栏与极窄抽屉共用，避免两处重复渲染。 -->
<script setup>
import { t } from "@/i18n";
import ScIcon from "@/components/ScIcon.vue";

const props = defineProps({
  notes: { type: Array, default: () => [] },
  cats: { type: Array, default: () => [] },
  currentId: { type: [String, Number], default: "" },
  loading: { type: Boolean, default: false },
});

const emit = defineEmits(["select", "delete"]);

function catColor(id) {
  return props.cats.find((cat) => String(cat.nasId) === String(id ?? "0"))?.color || "";
}

function formatTime(value) {
  if (!value) return "";
  const date = new Date(Number(value));
  const now = new Date();
  if (date.toDateString() === now.toDateString()) {
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }
  return date.toLocaleDateString([], { month: "2-digit", day: "2-digit" });
}

function displayTitle(note) {
  return note.title || t("app.notes.untitled");
}
</script>

<template>
  <aside class="note-list">
    <div class="note-items">
      <p v-if="loading" class="note-empty">{{ $t("common.state.loading") }}</p>
      <p v-else-if="!notes.length" class="note-empty">{{ $t("app.notes.empty") }}</p>
      <button
        v-for="note in notes"
        v-else
        :key="note.id"
        type="button"
        class="note-item"
        :class="{ active: String(currentId) === String(note.id) }"
        @click="emit('select', note)"
      >
        <span class="note-rail" :style="{ background: catColor(note.catId) || 'transparent' }"></span>
        <span class="note-item-head">
          <span class="note-item-title">
            <ScIcon v-if="note.pinned" class="note-star" name="push_pin" :filled="true" size="12" />
            {{ displayTitle(note) }}
          </span>
          <span class="note-item-time">{{ formatTime(note.updateTime) }}</span>
        </span>
        <span class="note-item-preview">{{ note.preview || $t("app.notes.emptySummary") }}</span>
        <span class="note-item-delete" :title="$t('common.action.delete')" @click.stop="emit('delete', note)">×</span>
      </button>
    </div>
    <p class="note-count">{{ $t("app.notes.count", { count: notes.length }) }}</p>
  </aside>
</template>

<style scoped>
.note-list {
  display: flex;
  flex-direction: column;
  width: 100%;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface);
  overflow: hidden;
}

.note-items {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  scrollbar-width: none;
}

.note-items::-webkit-scrollbar {
  display: none;
}

.note-empty {
  padding: 24px 12px;
  text-align: center;
  font-size: 13px;
  color: var(--sc-on-surface-hint);
}

.note-item {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 5px;
  width: 100%;
  padding: 12px 30px 12px 14px;
  border: none;
  border-bottom: 1px solid var(--sc-outline);
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.note-item:hover {
  background: var(--hover);
}

.note-item.active {
  background: var(--sc-primary-soft);
}

.note-rail {
  position: absolute;
  top: 0;
  left: 0;
  width: 3px;
  height: 100%;
}

.note-item-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.note-item-title {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  color: var(--sc-on-surface);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note-star {
  flex: none;
  color: #d4a574;
}

.note-item-time {
  flex: none;
  font-size: 11px;
  color: var(--sc-on-surface-hint);
}

.note-item-preview {
  overflow: hidden;
  font-size: 12px;
  color: var(--sc-on-surface-hint);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note-item-delete {
  position: absolute;
  top: 8px;
  right: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 4px;
  color: var(--sc-on-surface-hint);
  font-size: 14px;
  line-height: 1;
  opacity: 0;
}

.note-item:hover .note-item-delete {
  opacity: 1;
}

.note-item-delete:hover {
  background: var(--sc-error-soft);
  color: var(--sc-error);
}

.note-count {
  padding: 8px 12px;
  border-top: 1px solid var(--sc-outline);
  font-size: 12px;
  color: var(--sc-on-surface-hint);
}

/* 中窄屏进一步让出编辑区宽度，摘要收起，仅保留标题与时间。 */
@media (max-width: 1000px) {
  .note-item {
    gap: 3px;
    padding-top: 10px;
    padding-bottom: 10px;
  }

  .note-item-preview {
    display: none;
  }
}
</style>
