<script setup>
defineProps({
  title: {
    type: String,
    required: true,
  },
  description: {
    type: String,
    default: "",
  },
  // 占满可用高度，仅适合以列表/表格为主体的页面
  fill: {
    type: Boolean,
    default: false,
  },
});
</script>

<template>
  <section class="page" :class="{ 'page-fill': fill }">
    <header class="page-head">
      <div class="page-head-top">
        <div>
          <h1>{{ title }}</h1>
          <p v-if="description">{{ description }}</p>
        </div>
        <div class="page-actions">
          <slot name="actions" />
        </div>
      </div>
      <div v-if="$slots.breadcrumb" class="page-breadcrumb">
        <slot name="breadcrumb" />
      </div>
    </header>

    <div class="page-body" :class="{ 'page-body-fill': fill }">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.page-head {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.page-head-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.page-breadcrumb {
  display: flex;
  min-width: 0;
}

.page-head h1 {
  font-size: 20px;
  font-weight: 600;
}

.page-head p {
  margin-top: 2px;
  font-size: 13px;
  color: var(--text-soft);
}

.page-actions {
  display: flex;
  gap: 8px;
}

.page-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.page-fill {
  height: 100%;
  min-height: 0;
}

.page-body-fill {
  flex: 1;
  min-height: 0;
}
</style>
