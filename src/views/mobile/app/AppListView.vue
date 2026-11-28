<!-- 全部应用：对应 Nas.Android AppListActivity，按 nas_cfg_entry 统一分发。 -->
<script setup>
import AppIcon from "@/components/AppIcon.vue";
import { goTo } from "@/navigate";
import { ALL_APP_ENTRIES } from "@/views/common/quickEntries";
import "./app.css";
</script>

<template>
  <div class="ap-page">
    <ul class="ap-list">
      <li v-for="entry in ALL_APP_ENTRIES" :key="entry.code" class="ap-row ap-entry-row">
        <button type="button" class="ap-row-btn" @click="goTo(entry.page)">
          <span class="ap-icon"><AppIcon :name="entry.icon" /></span>
          <span class="ap-body">
            <span class="ap-name">{{ $t(entry.titleKey) }}</span>
          </span>
          <AppIcon class="ap-arrow" name="chevron-right" />
        </button>
        <div class="ap-entry-divider"></div>
      </li>
    </ul>
    <p v-if="!ALL_APP_ENTRIES.length" class="ap-empty">{{ $t("common.empty") }}</p>
  </div>
</template>
