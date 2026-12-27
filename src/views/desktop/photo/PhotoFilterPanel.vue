<!-- 桌面端智能筛选面板：直接映射 /NasDocImage/Pages 的现成筛选参数。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import { reactive, watch } from "vue";
import { emptyPhotoFilter, hasActiveFilter } from "@/composables/usePhotoLibrary";

const props = defineProps({
  filter: { type: Object, default: () => emptyPhotoFilter() },
});
const emit = defineEmits(["apply", "reset"]);

const form = reactive(emptyPhotoFilter());

watch(
  () => props.filter,
  (value) => {
    Object.assign(form, emptyPhotoFilter(), value);
  },
  { deep: true, immediate: true },
);

function apply() {
  emit("apply", {
    startDate: form.startDate,
    endDate: form.endDate,
    formats: form.formats,
    ratios: form.ratios,
    colors: form.colors,
    fromSize: form.fromSize === "" || form.fromSize == null ? null : Number(form.fromSize) * 1024,
    toSize: form.toSize === "" || form.toSize == null ? null : Number(form.toSize) * 1024,
    order: form.order,
    prop: form.order && form.order !== "orderName" ? "shoot_time" : "",
  });
}

function reset() {
  Object.assign(form, emptyPhotoFilter());
  emit("reset");
}
</script>

<template>
  <div class="pf-panel">
    <div class="pf-grid">
      <label class="pf-field">
        <span>{{ $t("photo.filter.startDate") }}</span>
        <input v-model="form.startDate" type="date" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.endDate") }}</span>
        <input v-model="form.endDate" type="date" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.format") }}</span>
        <input v-model="form.formats" type="text" placeholder="JPG, PNG" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.ratio") }}</span>
        <input v-model="form.ratios" type="text" placeholder="16:9, 4:3" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.colors") }}</span>
        <input v-model="form.colors" type="text" placeholder="#RRGGBB" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.fromSize") }}</span>
        <input v-model="form.fromSize" type="number" min="0" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.toSize") }}</span>
        <input v-model="form.toSize" type="number" min="0" />
      </label>
      <label class="pf-field">
        <span>{{ $t("photo.filter.order") }}</span>
        <select v-model="form.order">
          <option value="">{{ $t("photo.filter.orderNewest") }}</option>
          <option value="asc">{{ $t("photo.filter.orderOldest") }}</option>
          <option value="name">{{ $t("photo.filter.orderName") }}</option>
        </select>
      </label>
    </div>
    <div class="pf-actions">
      <ScButton @click="reset">{{ $t("photo.filter.reset") }}</ScButton>
      <ScButton type="primary" :disabled="!hasActiveFilter(form) && !form.fromSize && !form.toSize" @click="apply">
        {{ $t("photo.filter.apply") }}
      </ScButton>
    </div>
  </div>
</template>

<style scoped>
.pf-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--sc-outline);
  border-radius: 8px;
  background: var(--sc-surface-variant);
}

.pf-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
  gap: 10px;
}

.pf-field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
}

.pf-field span {
  color: var(--sc-on-surface-hint);
}

.pf-field input,
.pf-field select {
  min-height: 33px;
  padding: 4px 8px;
  border: 1px solid var(--sc-outline);
  border-radius: 6px;
  background: var(--sc-surface);
  color: var(--sc-on-surface);
  font-size: 13px;
}

.pf-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
