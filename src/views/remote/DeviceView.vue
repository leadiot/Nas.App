/**
* 设备空间视图
*/
<script setup>
import PageShell from "@/components/PageShell.vue";
import RemoteBrowser from "@/components/RemoteBrowser.vue";
</script>

<template>
  <PageShell :title="$t('files.remote.devices')" :description="$t('files.remote.description')">
    <RemoteBrowser space="devices" />
  </PageShell>
</template>
