<script setup>
import { computed, onMounted, ref } from "vue";
import { getAppInfo } from "@/api";
import { logout, session } from "@/session";

const version = ref("");

const displayName = computed(
  () => session.info?.user_names || session.info?.terminal_names || "",
);
const initial = computed(() => (displayName.value || "N").charAt(0).toUpperCase());

onMounted(async () => {
  try {
    const info = await getAppInfo();
    version.value = info?.version ? `v${info.version}` : "";
  } catch {
    version.value = "";
  }
});

async function handleLogout() {
  try {
    await logout();
  } catch {
    // 本地登出失败不阻塞界面切换
  }
}
</script>

<template>
  <div class="mine">
    <section class="card profile">
      <span class="avatar">{{ initial }}</span>
      <div class="profile-text">
        <p class="name">{{ displayName || "—" }}</p>
        <p class="code">{{ session.info?.terminal_codes || "—" }}</p>
      </div>
    </section>

    <section class="card rows">
      <div class="row">
        <span class="label">{{ $t("bind.host") }}</span>
        <span class="value">{{ session.info?.host || "—" }}</span>
      </div>
      <div class="row">
        <span class="label">{{ $t("mine.version") }}</span>
        <span class="value">{{ version || "—" }}</span>
      </div>
    </section>

    <button type="button" class="logout" @click="handleLogout">
      {{ $t("layout.logout") }}
    </button>
  </div>
</template>

<style scoped>
.mine {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: 100%;
  max-width: 560px;
  margin: 0 auto;
}

.card {
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel-alt);
}

.profile {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 16px 14px;
}

.avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 46px;
  flex: none;
  border-radius: 50%;
  background: var(--brand);
  color: #ffffff;
  font-size: 19px;
  font-weight: 600;
}

.profile-text {
  min-width: 0;
}

.name {
  font-size: 16px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.code {
  margin-top: 2px;
  font-size: 12px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rows {
  padding: 0 14px;
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 0;
}

.row + .row {
  border-top: 1px solid var(--border);
}

.label {
  flex: none;
  font-size: 13px;
  color: var(--text-soft);
}

.value {
  min-width: 0;
  font-size: 13px;
  color: var(--text);
  word-break: break-all;
  text-align: right;
}

.logout {
  height: 44px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  color: var(--danger);
  font-size: 14px;
}

.logout:active {
  background: #fdf0f0;
  border-color: var(--danger);
}
</style>