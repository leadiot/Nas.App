<script setup>
import { computed } from "vue";

const props = defineProps({
  columns: {
    type: Array,
    required: true,
  },
  rows: {
    type: Array,
    required: true,
  },
  rowKey: {
    type: String,
    default: "id",
  },
  modelValue: {
    type: Array,
    default: () => [],
  },
  selectable: {
    type: Boolean,
    default: true,
  },
  loading: {
    type: Boolean,
    default: false,
  },
  emptyText: {
    type: String,
    default: "",
  },
  clickable: {
    type: Boolean,
    default: false,
  },
  rowClass: {
    type: Function,
    default: null,
  },
});

const emit = defineEmits(["update:modelValue", "row-click", "row-dblclick"]);

// 选中态用 Set 判定：长列表下 every/includes 会退化成 O(n×m)。
const selectedSet = computed(() => new Set(props.modelValue));

const allSelected = computed(
  () =>
    props.rows.length > 0 &&
    props.rows.every((row) => selectedSet.value.has(row[props.rowKey])),
);

function isSelected(row) {
  return selectedSet.value.has(row[props.rowKey]);
}

function toggleAll() {
  const ids = props.rows.map((row) => row[props.rowKey]);

  if (allSelected.value) {
    const idSet = new Set(ids);
    emit(
      "update:modelValue",
      props.modelValue.filter((id) => !idSet.has(id)),
    );
    return;
  }

  emit("update:modelValue", [...new Set([...props.modelValue, ...ids])]);
}

function toggleRow(row) {
  const id = row[props.rowKey];

  if (isSelected(row)) {
    emit(
      "update:modelValue",
      props.modelValue.filter((value) => value !== id),
    );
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
    typeof column.cellClass === "function"
      ? column.cellClass(row)
      : column.cellClass;

  return [column.class, extra];
}
</script>

<template>
  <div class="table-wrap">
    <table class="data-table">
      <thead>
        <tr>
          <th v-if="selectable" class="col-check">
            <input
              type="checkbox"
              :checked="allSelected"
              :disabled="loading || rows.length === 0"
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
          <td
            :colspan="columns.length + (selectable ? 1 : 0)"
            class="empty-row"
          >
            {{ $t("common.loading") }}
          </td>
        </tr>
        <tr v-else-if="rows.length === 0">
          <td
            :colspan="columns.length + (selectable ? 1 : 0)"
            class="empty-row"
          >
            <slot name="empty">{{ emptyText }}</slot>
          </td>
        </tr>
        <template v-else>
          <tr
            v-for="row in rows"
            :key="row[rowKey]"
            :class="[
              rowClass ? rowClass(row) : '',
              { clickable, selected: isSelected(row) },
            ]"
            @click="emit('row-click', row)"
            @dblclick="emit('row-dblclick', row)"
          >
            <td v-if="selectable" class="col-check" @click.stop>
              <input
                type="checkbox"
                :checked="isSelected(row)"
                @change="toggleRow(row)"
              />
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
