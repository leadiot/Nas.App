/**
* 关于视图
*/
<script setup>
import PageShell from "@/components/PageShell.vue";
</script>

<template>
  <PageShell :title="$t('about.title')" :description="$t('about.description')">
    <div class="about">
      <p>{{ $t("about.stack") }}</p>
      <p>{{ $t("about.plan") }}</p>
      <p class="muted">{{ $t("about.origin") }}</p>
    </div>
  </PageShell>
</template>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-width: 640px;
  color: var(--text-soft);
}

.muted {
  color: var(--muted);
  font-size: 13px;
}
</style>
