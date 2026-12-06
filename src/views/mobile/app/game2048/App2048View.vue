<!-- 2048：对应 Nas.Android App2048Activity / Game2048View。 -->
<script setup>
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useBackHandler } from "@/composables/useBackHandler";

const BEST_KEY = "game_2048.best_score";
const SIZE = 4;

const tiles = ref([]);
const score = ref(0);
const best = ref(0);
// 与原生一致：一局只弹一次胜利提示，关闭后继续挑战直到无法移动
const won = ref(false);
const dialog = ref(null);
const start = ref({ x: 0, y: 0 });

useBackHandler(dialog, () => { dialog.value = null; });

function emptyBoard() {
  return Array.from({ length: SIZE }, () => Array(SIZE).fill(0));
}

function addTile(board) {
  const empty = [];
  for (let x = 0; x < SIZE; x += 1) {
    for (let y = 0; y < SIZE; y += 1) {
      if (!board[x][y]) {
        empty.push([x, y]);
      }
    }
  }
  if (!empty.length) {
    return;
  }
  const [x, y] = empty[Math.floor(Math.random() * empty.length)];
  board[x][y] = Math.random() < 0.9 ? 2 : 4;
}

function newGame() {
  tiles.value = emptyBoard();
  addTile(tiles.value);
  addTile(tiles.value);
  score.value = 0;
  won.value = false;
  dialog.value = null;
}

function requestNewGame() {
  dialog.value = "new";
}

function canMove(board) {
  for (let x = 0; x < SIZE; x += 1) {
    for (let y = 0; y < SIZE; y += 1) {
      const value = board[x][y];
      if (!value) return true;
      if (x < SIZE - 1 && board[x + 1][y] === value) return true;
      if (y < SIZE - 1 && board[x][y + 1] === value) return true;
    }
  }
  return false;
}

function slideLine(line) {
  const values = line.filter(Boolean);
  const result = [];
  let gained = 0;
  for (let i = 0; i < values.length; i += 1) {
    if (values[i] === values[i + 1]) {
      const next = values[i] * 2;
      result.push(next);
      gained += next;
      i += 1;
    } else {
      result.push(values[i]);
    }
  }
  while (result.length < SIZE) {
    result.push(0);
  }
  return { values: result, gained };
}

function move(dx, dy) {
  if (dialog.value) {
    return;
  }
  const board = tiles.value.map((row) => [...row]);
  let gained = 0;
  let changed = false;

  for (let i = 0; i < SIZE; i += 1) {
    let line = dx ? [...board[i]] : board.map((row) => row[i]);
    if (dx === 1 || dy === 1) {
      line = line.reverse();
    }
    const result = slideLine(line);
    gained += result.gained;
    if (result.values.some((value, at) => value !== line[at])) {
      changed = true;
    }
    for (let j = 0; j < SIZE; j += 1) {
      const target = dx === 1 || dy === 1 ? SIZE - 1 - j : j;
      if (dx) {
        board[i][target] = result.values[j];
      } else {
        board[target][i] = result.values[j];
      }
    }
  }

  if (!changed) {
    return;
  }
  score.value += gained;
  if (score.value > best.value) {
    best.value = score.value;
    localStorage.setItem(BEST_KEY, String(best.value));
  }
  addTile(board);
  tiles.value = board;

  const flat = board.flat();
  if (flat.includes(2048) && !won.value) {
    won.value = true;
    dialog.value = "win";
  } else if (!canMove(board)) {
    dialog.value = "over";
  }
}

function onKey(event) {
  const actions = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };
  const action = actions[event.key];
  if (!action) {
    return;
  }
  event.preventDefault();
  move(...action);
}

function onTouchStart(event) {
  const touch = event.changedTouches?.[0];
  start.value = { x: touch?.clientX ?? 0, y: touch?.clientY ?? 0 };
}

function onTouchEnd(event) {
  const touch = event.changedTouches?.[0];
  if (!touch) {
    return;
  }
  const dx = touch.clientX - start.value.x;
  const dy = touch.clientY - start.value.y;
  if (Math.max(Math.abs(dx), Math.abs(dy)) < 24) {
    return;
  }
  if (Math.abs(dx) > Math.abs(dy)) {
    move(dx > 0 ? 1 : -1, 0);
  } else {
    move(0, dy > 0 ? 1 : -1);
  }
}

function valueClass(value) {
  return value >= 2048 && value !== 2048 ? "vsuper" : `v${value}`;
}

onMounted(() => {
  best.value = Number(localStorage.getItem(BEST_KEY) ?? 0) || 0;
  newGame();
  window.addEventListener("keydown", onKey);
});
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<template>
  <div class="game-page">
    <!-- 分数卡：两张均分整行，数值等宽居中 -->
    <div class="game-scores">
      <div class="score-card">
        <span class="score-label">{{ $t("app.game.score") }}</span>
        <strong class="score-value">{{ score }}</strong>
      </div>
      <div class="score-card">
        <span class="score-label">{{ $t("app.game.best") }}</span>
        <strong class="score-value">{{ best }}</strong>
      </div>
    </div>

    <!-- 棋盘在剩余高度里居中；矮屏时整页滚动，不压缩棋盘 -->
    <div class="game-stage">
      <div class="game-board" @touchstart.passive="onTouchStart" @touchend="onTouchEnd">
        <template v-for="(row, x) in tiles" :key="x">
          <div v-for="(value, y) in row" :key="y" class="cell" :class="valueClass(value)">
            {{ value || "" }}
          </div>
        </template>
      </div>
      <p class="game-hint">{{ $t("app.game.hint") }}</p>
    </div>

    <button type="button" class="game-new" @click="requestNewGame">
      {{ $t("app.game.new") }}
    </button>

    <div v-if="dialog" class="ap-dialog-mask ap-center-mask" @click.self="dialog = null">
      <div class="ap-dialog ap-center-dialog">
        <h3>
          {{ dialog === "new" ? $t("app.game.new") : dialog === "win" ? $t("app.game.win") : $t("app.game.over") }}
        </h3>
        <p class="ap-hint">
          {{
            dialog === "new"
              ? $t("app.game.newConfirm")
              : dialog === "win"
                ? $t("app.game.winMessage", { score })
                : $t("app.game.overMessage", { score })
          }}
        </p>
        <div class="ap-dialog-actions">
          <button v-if="dialog === 'win'" type="button" class="btn" @click="dialog = null">
            {{ $t("app.game.keepPlaying") }}
          </button>
          <button v-else-if="dialog === 'over'" type="button" class="btn" @click="dialog = null">
            {{ $t("common.close") }}
          </button>
          <button type="button" class="btn btn-primary" @click="newGame">{{ $t("app.game.new") }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 该页在 FLUSH_PAGE_KEYS 中（布局不加四周边衬）：页面自管留白并铺满高度 */
.game-page {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding: 12px 16px calc(16px + var(--inset-bottom));
  background: var(--bg);
}

.game-scores {
  display: flex;
  flex: none;
  gap: 8px;
}

.score-card {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  min-width: 0;
  padding: 8px 12px;
  border-radius: 10px;
  background: var(--brand);
  color: #ffffff;
}

.score-label {
  font-size: 12px;
  opacity: 0.85;
}

.score-value {
  overflow: hidden;
  font-size: 20px;
  font-weight: 700;
  line-height: 26px;
  font-variant-numeric: tabular-nums;
  text-overflow: ellipsis;
}

.game-stage {
  display: flex;
  /* 有余量时棋盘垂直居中，矮屏时按内容撑开整页滚动，不压缩棋盘 */
  flex: 1 0 auto;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 16px 0;
}

.game-board {
  display: grid;
  /* 用固定像素间距：百分比 gap 的行间距在高度自适应的网格里会让最后一行溢出底色 */
  --board-gap: clamp(6px, 2.2vw, 11px);
  grid-template-columns: repeat(4, 1fr);
  gap: var(--board-gap);
  width: 100%;
  /* 平板等宽屏上限制棋盘尺寸，避免方块与字号过大 */
  max-width: min(100%, 440px);
  padding: var(--board-gap);
  border-radius: 10px;
  background: #bbada0;
  touch-action: none;
  user-select: none;
  -webkit-user-select: none;
  -webkit-tap-highlight-color: transparent;
}

.cell {
  display: flex;
  align-items: center;
  justify-content: center;
  aspect-ratio: 1;
  border-radius: 6px;
  background: #cdc1b4;
  color: #776e65;
  font-size: clamp(18px, 7vw, 32px);
  font-weight: 700;
  transition: background-color 120ms ease, color 120ms ease;
}

/* 四位数起缩小字号，避免在窄屏方块内换行/溢出 */
.cell.v1024,
.cell.v2048,
.cell.vsuper {
  font-size: clamp(15px, 5.5vw, 26px);
}

.cell.v2 { background: #eee4da; }
.cell.v4 { background: #ede0c8; }
.cell.v8 { background: #f2b179; color: #fff; }
.cell.v16 { background: #f59563; color: #fff; }
.cell.v32 { background: #f67c5f; color: #fff; }
.cell.v64 { background: #f65e3b; color: #fff; }
.cell.v128 { background: #edcf72; color: #fff; }
.cell.v256 { background: #edcc61; color: #fff; }
.cell.v512 { background: #edc850; color: #fff; }
.cell.v1024 { background: #edc53f; color: #fff; }
.cell.v2048,
.cell.vsuper { background: #3c3a32; color: #fff; }

.game-hint {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}

.game-new {
  flex: none;
  width: 100%;
  min-height: 46px;
  border: 0;
  border-radius: 23px;
  background: var(--brand);
  color: #ffffff;
  font-size: 15px;
  font-weight: 600;
}

.game-new:active {
  opacity: 0.88;
}
</style>
