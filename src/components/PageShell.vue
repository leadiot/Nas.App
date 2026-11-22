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
});
</script>

<template>
  <section class="page">
    <header class="page-head">
      <div>
        <h1>{{ title }}</h1>
        <p v-if="description">{{ description }}</p>
      </div>
      <div class="page-actions">
        <slot name="actions" />
      </div>
    </header>

    <div class="page-body">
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
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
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
</style>
