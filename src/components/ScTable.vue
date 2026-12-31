<script setup>
import { computed } from "vue";
import ScCheckbox from "./ScCheckbox.vue";

/**
 * ScTable —— 桌面端数据表格（sc 体系），全项目列表页统一使用。
 * 选中态用 Set，长列表下避免 O(n×m)；类名与配色统一走 sc- 前缀与 sc-* 令牌。
 * 行状态类为 is-clickable / is-selected，选择列为 .sc-table__check，供页面 :deep() 覆盖。
 */
const props = defineProps({
  columns: { type: Array, required: true },
  rows: { type: Array, required: true },
  rowKey: { type: String, default: "id" },
  modelValue: { type: Array, default: () => [] },
  selectable: { type: Boolean, default: true },
  loading: { type: Boolean, default: false },
  emptyText: { type: String, default: "" },
  clickable: { type: Boolean, default: false },
  rowClass: { type: Function, default: null },
});

const emit = defineEmits(["update:modelValue", "row-click", "row-dblclick"]);

const selectedSet = computed(() => new Set(props.modelValue));
const allSelected = computed(
  () =>
    props.rows.length > 0 &&
    props.rows.every((row) => selectedSet.value.has(row[props.rowKey])),
);
const someSelected = computed(
  () => !allSelected.value && props.rows.some((row) => selectedSet.value.has(row[props.rowKey])),
);

function isSelected(row) {
  return selectedSet.value.has(row[props.rowKey]);
}
function toggleAll() {
  const ids = props.rows.map((row) => row[props.rowKey]);
  if (allSelected.value) {
    const idSet = new Set(ids);
    emit("update:modelValue", props.modelValue.filter((id) => !idSet.has(id)));
    return;
  }
  emit("update:modelValue", [...new Set([...props.modelValue, ...ids])]);
}
function toggleRow(row) {
  const id = row[props.rowKey];
  if (isSelected(row)) {
    emit("update:modelValue", props.modelValue.filter((value) => value !== id));
    return;
  }
  emit("update:modelValue", [...props.modelValue, id]);
}
function columnStyle(column) {
  const style = {};
  if (column.width) style.width = `${column.width}px`;
  if (column.minWidth) style.minWidth = `${column.minWidth}px`;
  return Object.keys(style).length ? style : null;
}
function headerClass(column) {
  return typeof column.class === "string" ? column.class : "";
}
function cellClass(column, row) {
  const extra =
    typeof column.cellClass === "function" ? column.cellClass(row) : column.cellClass;
  return [column.class, extra];
}
</script>

<template>
  <div class="sc-table-wrap">
    <table class="sc-table">
      <thead>
        <tr>
          <th v-if="selectable" class="sc-table__check">
            <ScCheckbox
              :checked="allSelected"
              :indeterminate="someSelected"
              :disabled="loading || rows.length === 0"
              :aria-label="$t('common.action.selectAll')"
              @change="toggleAll"
            />
          </th>
          <th
            v-for="column in columns"
            :key="column.key"
            :class="headerClass(column)"
            :style="columnStyle(column)"
          >
            {{ $t(column.label) }}
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-if="loading">
          <td :colspan="columns.length + (selectable ? 1 : 0)" class="sc-table__empty">
            {{ $t("common.state.loading") }}
          </td>
        </tr>
        <tr v-else-if="rows.length === 0">
          <td :colspan="columns.length + (selectable ? 1 : 0)" class="sc-table__empty">
            <slot name="empty">{{ emptyText }}</slot>
          </td>
        </tr>
        <template v-else>
          <tr
            v-for="row in rows"
            :key="row[rowKey]"
            :class="[
              rowClass ? rowClass(row) : '',
              { 'is-clickable': clickable, 'is-selected': isSelected(row) },
            ]"
            @click="emit('row-click', row)"
            @dblclick="emit('row-dblclick', row)"
          >
            <td v-if="selectable" class="sc-table__check" @click.stop>
              <ScCheckbox :checked="isSelected(row)" @change="toggleRow(row)" />
            </td>
            <td
              v-for="column in columns"
              :key="column.key"
              :class="cellClass(column, row)"
              :style="columnStyle(column)"
            >
              <slot :name="`cell-${column.key}`" :row="row" :column="column">
                {{ row[column.key] }}
              </slot>
            </td>
          </tr>
        </template>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
/* 单元格文本类（cell-name / file-mark 等）由调用方传入，沿用 main.css 全局定义 */
.sc-table-wrap {
  overflow: auto;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-background);
}
.sc-table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--sc-font-sm);
  background: var(--sc-surface);
}
.sc-table th {
  position: sticky;
  top: 0;
  z-index: 1;
  padding: 10px 12px;
  border-bottom: 1px solid var(--sc-outline);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-xs);
  font-weight: 600;
  text-align: left;
  white-space: nowrap;
}
.sc-table td {
  padding: 9px 12px;
  border-bottom: 1px solid var(--sc-outline);
  color: var(--sc-on-surface-variant);
  white-space: nowrap;
}
.sc-table tbody tr:hover {
  background: var(--sc-hover);
}
.sc-table tbody tr.is-clickable {
  cursor: pointer;
}
.sc-table tbody tr.is-selected {
  background: var(--sc-primary-soft);
}
.sc-table__check {
  width: 36px;
}
td.sc-table__empty {
  padding: 36px 12px;
  color: var(--sc-on-surface-hint);
  text-align: center;
}
</style>
