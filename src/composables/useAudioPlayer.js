/**
 * 统一音频播放器状态层（桌面 / 移动端共用）。
 *
 * 播放引擎按平台分派：
 * - 桌面 / 浏览器：模块级单例 <audio>，三态形态（顶栏 / 迷你 / 浮层）只是同一引擎的视图壳。
 * - Android：播放引擎在原生前台服务，本模块通过 window.__nasAudio bridge 收发命令与状态。
 *
 * 契约见 docs/spec/audio-player-redesign/bridge-contract.md。
 */
import { computed, reactive, readonly, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  remoteDelete,
  localDelete,
  audioBridge,
  musicFavorites,
  musicFavoriteToggle,
  musicList,
} from "@/api";
import { toastError } from "@/composables/useToast";
import { t } from "@/i18n";

const MODES = ["sequential", "repeatAll", "repeatOne", "shuffle"];
const STORAGE_KEY = "nas.audioPlayer";
const EXTERNAL = /^(https?:|data:|blob:|file:)/i;
const FORM_KEY = "nas.audioPlayer.form";

const state = reactive({
  queueId: "",
  tracks: [],
  index: 0,
  position: 0,
  duration: 0,
  playing: false,
  mode: "sequential",
  volume: 0.8,
  muted: false,
  form: "topbar", // 桌面形态：topbar | mini | full
  overlayOpen: false, // 桌面完整浮层开关
  timerMode: "", // "" | current | minutes
  timerRemaining: 0,
  error: "",
  // 收藏即「是否在默认歌单『我喜欢』」，由后端派生，不再写 localStorage。
  favorites: new Set(),
  // 默认歌单名称：后端允许用户重命名，收藏提示按真实名称展示。
  favoriteName: "",
  deleteSeq: 0, // 删除成功后递增，供列表页刷新
});

export const audioState = readonly(state);

// 播放失败（直链失效 / 解码失败）时提示一次：原生每秒回推同一错误，watch 只在值变化时触发，不会刷屏。
watch(
  () => state.error,
  (value) => {
    if (value) toastError(t("app.audioPlayer.error"));
  },
);

export const currentTrack = computed(() => state.tracks[state.index] || null);
export const favoritePlaylistName = computed(
  () => state.favoriteName || t("app.music.favorite"),
);
export const hasQueue = computed(() => state.tracks.length > 0);
export const modeLabelKey = computed(
  () =>
    ({
      sequential: "app.audioPlayer.modeSequential",
      repeatAll: "app.audioPlayer.modeRepeatAll",
      repeatOne: "app.audioPlayer.modeRepeatOne",
      shuffle: "app.audioPlayer.modeShuffle",
    })[state.mode] || "app.audioPlayer.modeSequential",
);

function hasBridge() {
  return typeof window !== "undefined" && Boolean(window.__nasAudio);
}

function bridge(action, payload) {
  return audioBridge(action, payload);
}

/** 从默认歌单刷新收藏集合与歌单名称；未绑定或浏览器预览时保持空集合。 */
async function refreshFavorites() {
  try {
    const [keys, list] = await Promise.all([
      musicFavorites(),
      musicList(t("app.music.favorite")),
    ]);
    state.favorites = new Set((keys ?? []).map(String));
    const header = (list ?? []).find((row) => Number(row.isDefault) === 2);
    state.favoriteName = header?.name || "";
  } catch {
    // 后端不可用时不阻断播放
  }
}

function persist() {
  if (hasBridge()) return; // 移动端由原生 SharedPreferences 持久化
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        queueId: state.queueId,
        tracks: state.tracks,
        index: state.index,
        position: state.position,
        mode: state.mode,
        volume: state.volume,
        muted: state.muted,
      }),
    );
  } catch {
    // 忽略存储失败
  }
}

function loadPersisted() {
  if (hasBridge()) return;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return;
    const data = JSON.parse(raw);
    if (!Array.isArray(data.tracks) || !data.tracks.length) return;
    state.queueId = String(data.queueId || "restored");
    state.tracks = data.tracks;
    state.index = Math.min(Math.max(0, Number(data.index) || 0), state.tracks.length - 1);
    state.position = Math.max(0, Number(data.position) || 0);
    state.mode = MODES.includes(data.mode) ? data.mode : "sequential";
    if (typeof data.volume === "number") state.volume = Math.min(1, Math.max(0, data.volume));
    state.muted = Boolean(data.muted);
  } catch {
    // 损坏的快照直接忽略
  }
}

function loadForm() {
  try {
    const value = localStorage.getItem(FORM_KEY);
    // 完整浮层不持久化打开状态：冷启动只恢复两种迷你形态，避免谁都不显示。
    if (["topbar", "mini"].includes(value)) state.form = value;
  } catch {
    // 忽略
  }
}

function saveForm() {
  try {
    localStorage.setItem(FORM_KEY, state.form);
  } catch {
    // 忽略
  }
}

// —— 桌面单例 <audio> ——
let audioEl = null;
let desktopBound = false;

function ensureAudio() {
  if (audioEl || typeof Audio === "undefined") return audioEl;
  audioEl = new Audio();
  audioEl.preload = "metadata";
  if (!desktopBound) {
    desktopBound = true;
    audioEl.addEventListener("loadedmetadata", () => {
      if (!hasBridge()) state.duration = Number.isFinite(audioEl.duration) ? audioEl.duration : 0;
    });
    audioEl.addEventListener("durationchange", () => {
      if (!hasBridge() && Number.isFinite(audioEl.duration)) state.duration = audioEl.duration;
    });
    audioEl.addEventListener("timeupdate", () => {
      if (hasBridge()) return;
      state.position = audioEl.currentTime || 0;
      if (Number.isFinite(audioEl.duration)) state.duration = audioEl.duration;
    });
    audioEl.addEventListener("play", () => {
      if (!hasBridge()) state.playing = true;
    });
    audioEl.addEventListener("pause", () => {
      if (!hasBridge()) state.playing = false;
    });
    audioEl.addEventListener("ended", () => handleEnded());
    audioEl.addEventListener("error", () => {
      if (!hasBridge()) state.error = "decode";
    });
  }
  return audioEl;
}

function trackSrc(track) {
  const value = String(track?.url || track?.path || "");
  if (!value) return "";
  if (EXTERNAL.test(value)) return value;
  try {
    return convertFileSrc(value);
  } catch {
    return value;
  }
}

function applyDesktopSrc(autoplay) {
  const el = ensureAudio();
  if (!el) return;
  const src = trackSrc(currentTrack.value);
  if (!src) {
    el.removeAttribute("src");
    return;
  }
  state.position = 0;
  state.duration = 0;
  state.error = "";
  el.src = src;
  el.volume = state.muted ? 0 : state.volume;
  el.load();
  if (autoplay) {
    el.play().catch(() => {
      state.playing = false;
    });
  }
}

function bridgeTracks() {
  return state.tracks.map((track) => ({
    name: track.name || "",
    url: String(track.url || track.path || ""),
    local: Boolean(track.local),
  }));
}

/** 打开歌单：只调用一次。tracks 为 {name,url,local,resId,deletePath,path}。 */
function loadQueue(tracks, index = 0, queueId) {
  state.tracks = Array.isArray(tracks) ? tracks.filter((item) => item && trackSrc(item)) : [];
  state.index = Math.min(Math.max(0, Number(index) || 0), Math.max(0, state.tracks.length - 1));
  state.queueId = String(queueId || `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`);
  state.error = "";
  if (hasBridge()) {
    bridge("load", {
      queueId: state.queueId,
      tracks: bridgeTracks(),
      index: state.index,
      mode: state.mode,
    });
  } else {
    applyDesktopSrc(true);
  }
  persist();
}

function togglePlay() {
  if (hasBridge()) {
    bridge("toggle");
    return;
  }
  const el = ensureAudio();
  if (!el || !trackSrc(currentTrack.value)) return;
  if (el.paused) {
    el.play().catch(() => {
      state.playing = false;
    });
  } else {
    el.pause();
  }
}

function play() {
  if (hasBridge()) {
    bridge("play");
    return;
  }
  const el = ensureAudio();
  if (!el) return;
  if (!el.src && currentTrack.value) applyDesktopSrc(false);
  el?.play().catch(() => {
    state.playing = false;
  });
}

function pause() {
  if (hasBridge()) {
    bridge("pause");
    return;
  }
  audioEl?.pause();
}

function pickIndex(delta) {
  const total = state.tracks.length;
  if (!total) return state.index;
  if (state.mode === "shuffle" && total > 1) {
    let next = state.index;
    while (next === state.index) next = Math.floor(Math.random() * total);
    return next;
  }
  return (state.index + delta + total) % total;
}

function next(autoplay = true) {
  if (hasBridge()) {
    bridge("next");
    return;
  }
  if (!state.tracks.length) return;
  state.index = pickIndex(1);
  applyDesktopSrc(autoplay);
  persist();
}

function prev() {
  if (hasBridge()) {
    bridge("prev");
    return;
  }
  const el = ensureAudio();
  if (el && el.currentTime > 5) {
    el.currentTime = 0;
    return;
  }
  if (!state.tracks.length) return;
  if (state.mode === "repeatOne" && el) {
    el.currentTime = 0;
    el.play().catch(() => {});
    return;
  }
  state.index = pickIndex(-1);
  applyDesktopSrc(true);
  persist();
}

function handleEnded() {
  if (hasBridge()) return; // 原生侧处理 ended
  if (state.mode === "repeatOne" && audioEl) {
    audioEl.currentTime = 0;
    audioEl.play().catch(() => {});
    return;
  }
  if (state.mode === "sequential" && state.index >= state.tracks.length - 1) {
    state.playing = false;
    return;
  }
  next(true);
}

function seek(position) {
  const value = Math.max(0, Number(position) || 0);
  if (hasBridge()) {
    // 前端 store 用秒，原生 ExoPlayer 用毫秒；只有 bridge 边界需要换算。
    bridge("seek", { position: value * 1000 });
    return;
  }
  if (audioEl && Number.isFinite(audioEl.duration)) {
    audioEl.currentTime = Math.min(value, audioEl.duration);
  }
  state.position = value;
}

/** 选中队列第 at 首：当前项则切换播放，否则切歌。 */
function selectTrack(at) {
  const index = Math.min(Math.max(0, Number(at) || 0), Math.max(0, state.tracks.length - 1));
  if (index === state.index) {
    togglePlay();
    return;
  }
  state.index = index;
  if (hasBridge()) {
    // 选中指定曲目用绝对定位（仅用户显式选中时用），原生侧按此打开对应项
    bridge("select", { index });
  } else {
    applyDesktopSrc(true);
  }
  persist();
}

function setMode(mode) {
  if (!MODES.includes(mode)) return;
  state.mode = mode;
  if (hasBridge()) bridge("setMode", { mode });
  persist();
}

function cycleMode() {
  setMode(MODES[(MODES.indexOf(state.mode) + 1) % MODES.length]);
}

function setVolume(value) {
  const volume = Math.min(1, Math.max(0, Number(value) || 0));
  state.volume = volume;
  state.muted = volume === 0;
  if (!hasBridge() && audioEl) audioEl.volume = state.muted ? 0 : volume;
  persist();
}

function toggleMute() {
  state.muted = !state.muted;
  if (!hasBridge() && audioEl) audioEl.volume = state.muted ? 0 : state.volume;
  persist();
}

function setTimer(mode, seconds = 0) {
  state.timerMode = mode;
  state.timerRemaining = mode === "minutes" ? Math.max(0, Number(seconds) || 0) : 0;
  if (hasBridge()) bridge("setTimer", { mode, seconds: state.timerRemaining });
}

/** 从队列移除指定项（删除源文件与仅移出列表都要调）。 */
function remove(at) {
  if (!state.tracks.length) return;
  const index = Math.min(Math.max(0, Number(at) || 0), state.tracks.length - 1);
  const currentBefore = state.index;
  const removesCurrent = index === currentBefore;
  state.tracks.splice(index, 1);
  if (hasBridge()) {
    bridge("remove", { index });
  } else if (audioEl && removesCurrent) {
    audioEl.pause();
  }
  // 删除当前曲之前的项时，当前曲本身不变，只校正下标，避免无谓地重播。
  if (index < currentBefore) state.index = Math.max(0, state.index - 1);
  if (state.index >= state.tracks.length) state.index = Math.max(0, state.tracks.length - 1);
  if (!state.tracks.length) {
    state.playing = false;
    if (!hasBridge()) audioEl?.removeAttribute("src");
  } else if (!hasBridge() && removesCurrent) {
    applyDesktopSrc(state.playing);
  }
  persist();
}

/** 删除当前曲目源文件：先调后端删除，再同步移除队列。 */
async function deleteCurrent() {
  const track = currentTrack.value;
  if (!track || (!track.resId && !track.deletePath)) return false;
  if (track.resId) {
    await remoteDelete([track.resId]);
  } else {
    await localDelete(track.deletePath);
  }
  remove(state.index);
  state.deleteSeq += 1;
  return true;
}

/** 收藏标识：远端曲目用文件编号，本地文件用路径，与后端默认歌单口径一致。 */
function favoriteKey(track) {
  if (!track) return "";
  return String(track.resId || track.path || track.url || "");
}

function isFavorite(track) {
  const key = favoriteKey(track);
  return Boolean(key) && state.favorites.has(key);
}

/** 切换收藏：心形恒表示「是否在『我喜欢』」，与播放来源无关。 */
async function toggleFavorite() {
  const track = currentTrack.value;
  if (!track) return false;
  const resId = String(track.resId || "");
  const url = String(track.path || (resId ? "" : track.url) || "");
  if (!resId && !url) return false;

  const key = favoriteKey(track);
  const favorite = await musicFavoriteToggle({
    resId,
    name: track.name || "",
    local: track.local ? 2 : 1,
    url,
  });
  const next = new Set(state.favorites);
  if (favorite) next.add(key);
  else next.delete(key);
  state.favorites = next;
  return favorite;
}

function setForm(form) {
  if (!["topbar", "mini", "full"].includes(form)) return;
  state.form = form;
  state.overlayOpen = form === "full";
  saveForm();
}

function openOverlay() {
  state.form = "full";
  state.overlayOpen = true;
  saveForm();
}

function closeOverlay() {
  state.overlayOpen = false;
  state.form = state.form === "full" ? "topbar" : state.form;
  saveForm();
}

function stop() {
  if (hasBridge()) {
    bridge("stop");
  } else {
    audioEl?.pause();
    audioEl?.removeAttribute("src");
  }
  state.tracks = [];
  state.queueId = "";
  state.index = 0;
  state.position = 0;
  state.duration = 0;
  state.playing = false;
  state.error = "";
  state.overlayOpen = false;
  state.form = "topbar";
  saveForm();
  state.timerMode = "";
  state.timerRemaining = 0;
  persist();
}

/** 原生回推状态（挂到 window.__nasAudioState 后由 Kotlin 调用）。 */
function applyRemoteState(json) {
  try {
    const data = typeof json === "string" ? JSON.parse(json) : json;
    if (!data || typeof data !== "object") return;
    state.queueId = String(data.queueId ?? state.queueId);
    state.index = Math.max(0, Number(data.index) || 0);
    // 原生回推毫秒，前端 store 与格式化统一使用秒。
    state.position = Math.max(0, Number(data.position) || 0) / 1000;
    state.duration = Math.max(0, Number(data.duration) || 0) / 1000;
    state.playing = Boolean(data.playing);
    if (MODES.includes(data.mode)) state.mode = data.mode;
    state.timerMode = String(data.timerMode ?? state.timerMode);
    state.timerRemaining = Math.max(0, Number(data.timerRemaining) || 0);
    state.error = String(data.error ?? "");
  } catch {
    // 忽略格式错误的状态回推
  }
}

let remoteTimer = null;

/** 移动端：安装状态回推回调并启动 1 秒进度拉取。 */
function attachRemote() {
  if (!hasBridge()) return;
  window.__nasAudioState = applyRemoteState;
  bridge("queryState");
  if (remoteTimer) return;
  remoteTimer = window.setInterval(() => {
    if (!hasBridge()) {
      window.clearInterval(remoteTimer);
      remoteTimer = null;
      return;
    }
    bridge("queryState");
  }, 1000);
}

function detachRemote() {
  if (remoteTimer) {
    window.clearInterval(remoteTimer);
    remoteTimer = null;
  }
}

let initialized = false;

/** 应用启动时调用一次：恢复持久化快照、形态与收藏，移动端安装桥接。 */
function init() {
  if (initialized) return;
  initialized = true;
  loadPersisted();
  loadForm();
  refreshFavorites();
  if (hasBridge()) attachRemote();
  else if (state.tracks.length) applyDesktopSrc(false);
}

function formatTime(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  const minute = Math.floor(total / 60);
  return `${String(minute).padStart(2, "0")}:${String(total % 60).padStart(2, "0")}`;
}

export function useAudioPlayer() {
  return {
    state: audioState,
    currentTrack,
    favoritePlaylistName,
    hasQueue,
    modeLabelKey,
    init,
    loadQueue,
    togglePlay,
    play,
    pause,
    next,
    prev,
    goPrev: prev,
    goNext: next,
    selectTrack,
    seek,
    setMode,
    cycleMode,
    setVolume,
    toggleMute,
    setTimer,
    remove,
    deleteCurrent,
    isFavorite,
    toggleFavorite,
    refreshFavorites,
    setForm,
    openOverlay,
    closeOverlay,
    stop,
    attachRemote,
    detachRemote,
    formatTime,
    MODES,
  };
}
