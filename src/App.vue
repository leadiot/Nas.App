<script setup>
import { onMounted, onUnmounted } from "vue";
import MainLayout from "@/layouts/MainLayout.vue";
import BindView from "@/views/BindView.vue";
import { openAppDir } from "@/api";
import { bootstrap, session } from "@/session";

function onKeydown(event) {
  if (!event.ctrlKey || event.altKey || event.shiftKey || event.metaKey) {
    return;
  }

  const kind = event.key === "1" ? "exe" : event.key === "2" ? "data" : "";
  if (!kind) {
    return;
  }

  event.preventDefault();
  openAppDir(kind).catch((error) => console.error(error));
}

onMounted(() => {
  bootstrap();
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <div v-if="session.phase === 'loading'" class="boot">
    <span class="boot-mark">N</span>
    <p class="boot-text">{{ $t("boot.loading") }}</p>
    <p v-if="session.error" class="boot-error">{{ session.error }}</p>
  </div>

  <BindView v-else-if="session.phase === 'bind'" />

  <MainLayout v-else />
</template>

<style scoped>
.boot {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  height: 100%;
  background: var(--bg);
}

.boot-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 46px;
  border-radius: 12px;
  background: var(--accent);
  color: #ffffff;
  font-size: 20px;
  font-weight: 700;
  animation: pulse 1.4s ease-in-out infinite;
}

.boot-text {
  font-size: 13px;
  color: var(--muted);
}

.boot-error {
  max-width: 480px;
  padding: 0 24px;
  font-size: 12px;
  color: var(--danger);
  text-align: center;
  word-break: break-all;
}

@keyframes pulse {
  0%,
  100% {
    transform: scale(1);
    opacity: 1;
  }
  50% {
    transform: scale(0.94);
    opacity: 0.75;
  }
}
</style>
