<!--
 * 同步目录移动端列表：原生行样式，左滑露出「详情 / 编辑」，右侧播放暂停当前同步。
 -->
<script setup>
import { ref } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import { t } from "@/i18n";
import { WATCH } from "@/enums";
import { formatTime } from "@/utils/format";

defineProps({
  rows: { type: Array, default: () => [] },
  loading: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  error: { type: String, default: "" },
  notice: { type: String, default: "" },
  active: { type: Boolean, default: false },
});

const emit = defineEmits(["create", "edit", "logs", "toggle"]);

const WATCH_TEXT = {
  [WATCH.IDLE]: "sync.tasks.state.pending",
  [WATCH.RUNNING]: "sync.tasks.state.running",
  [WATCH.PAUSED]: "sync.tasks.state.paused",
  [WATCH.STOPPED]: "sync.tasks.state.stopped",
};

// 左滑露出的菜单宽度，与原生 CfgFolderSwipeCallback 的 160dp 对齐
const SWIPE_WIDTH = 160;

const openRowId = ref(null);
const swipe = ref({ id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false });
let swipedAt = 0;

function statusText(status) {
  const key = WATCH_TEXT[status?.watch];
  return key ? t(key) : t("sync.tasks.state.pending");
}

function isRunning(row) {
  return row.status?.watch === WATCH.RUNNING;
}

function rowDesc(row) {
  if (!row.enabled) {
    return t("common.disabled");
  }

  const status = row.status;
  if (!status) {
    return t("sync.tasks.state.stopped");
  }
  if (status.error) {
    return status.error;
  }

  const parts = [statusText(status)];
  if (status.watch === WATCH.RUNNING) {
    if (status.pendingUpload > 0) {
      parts.push(`${t("sync.tasks.pendingUpload")} ${status.pendingUpload}`);
    }
    if (status.pendingDownload > 0) {
      parts.push(`${t("sync.tasks.pendingDownload")} ${status.pendingDownload}`);
    }
    if (
      status.pendingUpload === 0 &&
      status.pendingDownload === 0 &&
      status.lastTime
    ) {
      parts.push(`${t("sync.tasks.lastSync")} ${formatTime(status.lastTime)}`);
    }
  }
  return parts.join(" · ");
}

function rowOffset(row) {
  if (swipe.value.active && swipe.value.id === row.id) {
    return swipe.value.dx;
  }
  return openRowId.value === row.id ? -SWIPE_WIDTH : 0;
}

function resetSwipe() {
  swipe.value = { id: null, startX: 0, startY: 0, base: 0, dx: 0, active: false };
}

function onTouchStart(event, row) {
  const touch = event.touches[0];
  if (!touch) {
    return;
  }

  if (openRowId.value && openRowId.value !== row.id) {
    openRowId.value = null;
  }

  const base = openRowId.value === row.id ? -SWIPE_WIDTH : 0;
  swipe.value = {
    id: row.id,
    startX: touch.clientX,
    startY: touch.clientY,
    base,
    dx: base,
    active: false,
  };
}

function onTouchMove(event, row) {
  const current = swipe.value;
  const touch = event.touches[0];
  if (!touch || current.id !== row.id) {
    return;
  }

  const deltaX = touch.clientX - current.startX;
  const deltaY = touch.clientY - current.startY;
  if (!current.active) {
    // 横向位移明显大于纵向才认定为左滑，避免抢走列表滚动
    if (Math.abs(deltaX) < 8 || Math.abs(deltaX) <= Math.abs(deltaY)) {
      return;
    }
    current.active = true;
  }

  event.preventDefault();
  current.dx = Math.max(-SWIPE_WIDTH, Math.min(0, current.base + deltaX));
}

function onTouchEnd(event, row) {
  const current = swipe.value;
  if (!current.active || current.id !== row.id) {
    resetSwipe();
    return;
  }

  openRowId.value = current.dx < -SWIPE_WIDTH / 2 ? row.id : null;
  swipedAt = Date.now();
  resetSwipe();
}

function onCreate() {
  openRowId.value = null;
  emit("create");
}

function openEdit(row) {
  openRowId.value = null;
  emit("edit", row);
}

function openLogs(row) {
  openRowId.value = null;
  emit("logs", row);
}

function onRowClick(row) {
  // 滑动手势结束时浏览器仍会补一次 click，忽略掉
  if (Date.now() - swipedAt < 400) {
    return;
  }

  if (openRowId.value === row.id) {
    openRowId.value = null;
    return;
  }

  openEdit(row);
}

function onWatchClick(row) {
  // 左滑结束时的合成 click 不应触发播放/暂停
  if (Date.now() - swipedAt < 400) {
    return;
  }

  openRowId.value = null;
  emit("toggle", row);
}
</script>

<template>
  <div class="mobile-folders">
    <Teleport v-if="active" to="#mobile-appbar-actions">
      <button
        type="button"
        class="appbar-add"
        :disabled="busy"
        :title="$t('sync.folders.create')"
        :aria-label="$t('sync.folders.create')"
        @click="onCreate"
      >
        <AppIcon name="plus" />
      </button>
    </Teleport>

    <div v-if="error" class="notice">{{ error }}</div>
    <div v-else-if="notice" class="notice success">{{ notice }}</div>

    <p v-if="loading && rows.length === 0" class="mf-empty">
      {{ $t("common.loading") }}
    </p>
    <p v-else-if="rows.length === 0" class="mf-empty">{{ $t("sync.folders.empty") }}</p>
    <ul v-else class="mf-list">
      <li v-for="row in rows" :key="row.id" class="mf-row">
        <div class="mf-swipe">
          <button type="button" class="mf-swipe-btn mf-detail" @click.stop="openLogs(row)">
            {{ $t("sync.folders.detail") }}
          </button>
          <button type="button" class="mf-swipe-btn mf-edit" @click.stop="openEdit(row)">
            {{ $t("common.edit") }}
          </button>
        </div>

        <div
          class="mf-foreground"
          :class="{ dragging: swipe.active && swipe.id === row.id }"
          :style="{ transform: `translateX(${rowOffset(row)}px)` }"
          @touchstart.passive="onTouchStart($event, row)"
          @touchmove="onTouchMove($event, row)"
          @touchend="onTouchEnd($event, row)"
          @touchcancel="onTouchEnd($event, row)"
          @click="onRowClick(row)"
        >
          <span class="mf-icon" aria-hidden="true">
            <AppIcon name="folder" />
          </span>

          <div class="mf-texts">
            <span class="mf-name" :title="row.name">{{ row.name }}</span>
            <span class="mf-desc" :class="{ danger: row.status?.error }" :title="rowDesc(row)">
              {{ rowDesc(row) }}
            </span>
          </div>

          <button
            type="button"
            class="mf-watch"
            :class="{ running: isRunning(row) }"
            :disabled="busy"
            :aria-label="isRunning(row) ? $t('sync.tasks.stop') : $t('sync.tasks.start')"
            @click.stop="onWatchClick(row)"
          >
            <AppIcon v-if="isRunning(row)" name="pause" />
            <AppIcon v-else name="play" />
          </button>

          <AppIcon class="mf-chevron" name="chevron-right" />
        </div>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.mobile-folders {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.appbar-add {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffff;
}

.appbar-add svg {
  width: 24px;
  height: 24px;
}

.appbar-add:active {
  background: rgba(255, 255, 255, 0.16);
}

.appbar-add:disabled {
  opacity: 0.5;
}

.mf-empty {
  padding: 36px 12px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}

.mf-list {
  margin: 0;
  padding: 0;
  overflow: hidden;
  list-style: none;
  border-top: 1px solid var(--border);
  background: var(--panel);
}

.mf-row {
  position: relative;
  overflow: hidden;
  background: var(--panel);
}

.mf-swipe {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
}

.mf-swipe-btn {
  width: 80px;
  border: 0;
  color: #ffffff;
  font-size: 14px;
}

.mf-detail {
  background: #525252;
}

.mf-edit {
  background: var(--brand);
}

.mf-foreground {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
  touch-action: pan-y;
  user-select: none;
  -webkit-user-select: none;
  will-change: transform;
  transition: transform 0.15s ease;
}

.mf-foreground.dragging {
  transition: none;
}

.mf-row:last-child .mf-foreground {
  border-bottom: 0;
}

.mf-icon {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--brand-soft);
  color: #ffd700;
}

.mf-icon svg {
  width: 22px;
  height: 22px;
}

.mf-texts {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.mf-name {
  overflow: hidden;
  color: var(--text);
  font-size: 15px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mf-desc {
  overflow: hidden;
  color: var(--muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mf-desc.danger {
  color: var(--danger);
}

.mf-watch {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--brand-soft);
  color: var(--text);
}

.mf-watch.running {
  color: var(--accent);
}

.mf-watch svg {
  width: 16px;
  height: 16px;
}

.mf-watch:disabled {
  opacity: 0.5;
}

.mf-chevron {
  flex: none;
  width: 18px;
  height: 18px;
  color: var(--muted);
}
</style>
