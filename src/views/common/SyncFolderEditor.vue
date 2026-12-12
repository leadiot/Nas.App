<!--
 * 同步目录编辑页：桌面端以对话框展示，移动端为全屏页面（对齐原生 CfgFolderActivity）。
 -->
<script setup>
import { computed, onMounted, ref, watch } from "vue";
import AppIcon from "@/components/AppIcon.vue";
import {
  mediaAccessStatus,
  mediaRequestAccess,
  remoteList,
  syncFolderDelete,
  syncFolderSave,
} from "@/api";
import { useLocalBrowser } from "@/composables/useLocalBrowser";
import { t } from "@/i18n";
import { isMobile } from "@/platform";
import {
  BOOLEAN,
  CONFLICT,
  DELETE_STRATEGY,
  FILE_KIND,
  FILE_TYPE,
  FREQUENCY,
  FREQUENCY_UNIT,
  PAGE,
  REMOTE_NODE,
  SYNC_MODE,
  WATCH,
} from "@/enums";
import { usePageToast } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const props = defineProps({
  folder: { type: Object, default: null },
  status: { type: Object, default: null },
  terminalCodes: { type: String, default: "" },
});

const emit = defineEmits(["close", "saved", "deleted"]);

const NODES = [
  { value: REMOTE_NODE.DEVICE, label: "sync.node.devices" },
  { value: REMOTE_NODE.PUBLIC, label: "sync.node.public" },
  { value: REMOTE_NODE.SECRET, label: "sync.node.secret" },
];

const SPACES = {
  [REMOTE_NODE.DEVICE]: "devices",
  [REMOTE_NODE.PUBLIC]: "public",
  [REMOTE_NODE.SECRET]: "secret",
};

const SYNC_OPTIONS = [
  { value: SYNC_MODE.UPLOAD, label: "sync.direction.uploadOnly" },
  { value: SYNC_MODE.DOWNLOAD, label: "sync.direction.downloadOnly" },
  { value: SYNC_MODE.BOTH, label: "sync.direction.twoWay" },
];

const INC_OPTIONS = [
  { value: BOOLEAN.NO, label: "sync.policy.full" },
  { value: BOOLEAN.YES, label: "sync.policy.incremental" },
];

const DSS_OPTIONS = [
  // { value: DELETE_STRATEGY.SKIP, label: "sync.delete.skip" },
  { value: DELETE_STRATEGY.LOGICAL, label: "sync.delete.logical" },
  { value: DELETE_STRATEGY.PHYSICAL, label: "sync.delete.physical" },
];

const CSS_OPTIONS = [
  // { value: CONFLICT.TIME_FIRST, label: "sync.conflict.timeFirst" },
  { value: CONFLICT.LOCAL_FIRST, label: "sync.conflict.localFirst" },
  { value: CONFLICT.REMOTE_FIRST, label: "sync.conflict.remoteFirst" },
  { value: CONFLICT.SMART, label: "sync.conflict.smart" },
];

const FEQ_OPTIONS = [
  { value: FREQUENCY.REALTIME, label: "sync.feq.realtime" },
  { value: FREQUENCY.INTERVAL, label: "sync.feq.interval" },
  { value: FREQUENCY.AT, label: "sync.feq.at" },
  { value: FREQUENCY.MANUAL, label: "sync.feq.manual" },
];

const FEQ_UNITS = [
  { value: FREQUENCY_UNIT.SECOND, label: "sync.unit.second" },
  { value: FREQUENCY_UNIT.MINUTE, label: "sync.unit.minute" },
  { value: FREQUENCY_UNIT.HOUR, label: "sync.unit.hour" },
  { value: FREQUENCY_UNIT.DAY, label: "sync.unit.day" },
];

const CATS = [
  { value: FILE_KIND.IMAGE, label: "sync.cat.image" },
  { value: FILE_KIND.AUDIO, label: "sync.cat.audio" },
  { value: FILE_KIND.VIDEO, label: "sync.cat.video" },
  { value: FILE_KIND.OFFICE, label: "sync.cat.office" },
  { value: FILE_KIND.ARCHIVE, label: "sync.cat.archive" },
];

const SIZE_UNITS = [
  { value: 1, label: "B" },
  { value: 1024, label: "KB" },
  { value: 1048576, label: "MB" },
  { value: 1073741824, label: "GB" },
];

const TABS = [
  { key: "basic", label: "sync.tab.basic" },
  { key: "policy", label: "sync.tab.policy" },
  { key: "include", label: "sync.tab.include" },
  { key: "exclude", label: "sync.tab.exclude" },
];

const mobile = isMobile();

/** 相册数据源标识，与 Rust 侧 media::MEDIA_SCHEME 保持一致。 */
const MEDIA_PATH = "media://external_primary";

const busy = ref(false);
const editorError = ref("");
const activeTab = ref("basic");
const deleting = ref(null);
const albumAccess = ref(null);

const pickerOpen = ref(false);
const {
  path: pickerPath,
  entries: pickerEntries,
  roots,
  loading: pickerLoading,
  error: pickerError,
  canGoUp,
  loadRoots,
  open: openDir,
  enter: enterDir,
  up: goUp,
} = useLocalBrowser();

// 目录选择器只展示用户目录：点开头的隐藏项与系统生成目录一律过滤
const SYSTEM_DIRS = new Set(["$RECYCLE.BIN", "System Volume Information", "LOST.DIR", "lost+dir"]);
const pickerDirs = computed(() =>
  pickerEntries.value.filter(
    (entry) => entry.isDir && !entry.name.startsWith(".") && !SYSTEM_DIRS.has(entry.name),
  ),
);

/** 去掉末尾分隔符，便于把当前路径和存储根做相等比较（保留 "/" 单字符根）。 */
function trimSep(value) {
  const text = String(value ?? "");
  return text.length > 1 ? text.replace(/[\\/]+$/, "") : text;
}

/**
 * 当前路径是否位于某个存储卷之下（含根自身），用于高亮切换条。
 * 前缀匹配而非精确相等：落在 C:\Users\xxx 时 C: 盘也应高亮。
 * Windows 盘符忽略大小写；其余路径按原样比较。
 */
function isPickerRoot(root) {
  const current = trimSep(pickerPath.value);
  const base = String(root ?? "");
  if (!current || !base) return false;

  const isDrive = /^[A-Za-z]:\\?$/.test(base);
  const norm = (s) => (isDrive ? s.toLowerCase() : s);
  const baseTrim = norm(base.replace(/[\\/]+$/, ""));
  const cur = norm(current);

  if (cur === baseTrim) return true;
  const sep = base.includes("\\") ? "\\" : "/";
  return cur.startsWith(baseTrim + sep);
}

/**
 * 存储卷显示名，与后端 android_ancestor_listing 保持一致：
 * Android 主存储为「内部存储」，外置卡取挂载点末段；其余（桌面盘符等）按原路径。
 */
function rootLabel(root) {
  const text = String(root ?? "");
  if (text === "/storage/emulated/0") return "内部存储";
  if (text.startsWith("/storage/")) {
    return text.split("/").filter(Boolean).pop() || text;
  }
  return text;
}

const remoteOpen = ref(false);
const remoteLoading = ref(false);
const remoteError = ref("");
const remoteSpace = ref("devices");
const remoteItems = ref([]);
const remoteSelected = ref(null);
const remoteStack = ref([{ id: "", name: "", path: "" }]);

usePageToast({ editorError, pickerError, remoteError });

const form = ref(props.folder ? folderToForm(props.folder) : emptyEditor());

const keepDaysEnabled = computed(
  () =>
    form.value.sync === SYNC_MODE.UPLOAD &&
    form.value.inc === BOOLEAN.YES,
);

/** 双向同步只走全量：禁用策略选择，并把取值固定为全量同步。 */
const incDisabled = computed(() => form.value.sync === SYNC_MODE.BOTH);

watch(
  () => form.value.sync,
  (sync) => {
    if (sync === SYNC_MODE.BOTH) {
      form.value.inc = BOOLEAN.NO;
    }
  },
  { immediate: true },
);

// 与原生一致：同步运行中不允许保存或删除
const running = computed(() => props.status?.watch === WATCH.RUNNING);

/** 相册数据源以 media:// 标识，指向系统媒体库而不是文件目录。 */
const mediaSource = computed(() =>
  String(form.value.localPath ?? "").trim().startsWith("media://"),
);

/** 相册备份只能单向上传，方向与删除策略不参与配置。 */
const albumHint = computed(() => {
  if (!mediaSource.value) {
    return "";
  }
  if (albumAccess.value?.partial) {
    return t("sync.folders.albumPartial");
  }
  return t("sync.folders.albumHint");
});

onMounted(async () => {
  if (!mediaSource.value || !mobile) {
    return;
  }
  try {
    albumAccess.value = await mediaAccessStatus();
  } catch {
    albumAccess.value = null;
  }
});

/** 切换为相册备份：先申请授权，再套用"仅上传 + 增量"的固定策略。 */
async function chooseAlbum() {
  if (busy.value) {
    return;
  }

  busy.value = true;
  editorError.value = "";

  try {
    albumAccess.value = await mediaRequestAccess();
    if (!albumAccess.value?.granted) {
      editorError.value = t("sync.folders.albumDenied");
      return;
    }
    form.value.localPath = MEDIA_PATH;
    form.value.sync = SYNC_MODE.UPLOAD;
    form.value.inc = BOOLEAN.YES;
    if (!form.value.name.trim()) {
      form.value.name = t("sync.folders.albumName");
    }
    suggestRemotePath(true);
  } catch (e) {
    editorError.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

const remoteCurrentPath = computed(
  () => remoteStack.value[remoteStack.value.length - 1]?.path || "",
);

function splitList(text) {
  return String(text ?? "")
    .split(/[;；,，\n]/)
    .map((part) => part.trim())
    .filter(Boolean);
}

function folderName(path) {
  return String(path ?? "")
    .split(/[\\/]/)
    .filter(Boolean)
    .pop() ?? "";
}

function splitSize(bytes, defaultUnit) {
  const value = Number(bytes ?? 0);
  if (value <= 0) {
    return { value: 0, unit: defaultUnit };
  }
  if (value < 1024) {
    return { value, unit: 1 };
  }
  if (value < 1024 * 1024) {
    return { value: Math.floor(value / 1024), unit: 1024 };
  }
  if (value < 1024 * 1024 * 1024) {
    return { value: Math.floor(value / (1024 * 1024)), unit: 1024 * 1024 };
  }
  return { value: Math.floor(value / (1024 * 1024 * 1024)), unit: 1024 * 1024 * 1024 };
}

function bytesOf(enabled, value, unit) {
  if (!enabled) {
    return 0;
  }

  return Math.max(0, Math.floor(Number(value || 0) * Number(unit || 1)));
}

function emptyEditor() {
  return {
    id: null,
    name: "",
    localPath: "",
    remoteNode: REMOTE_NODE.DEVICE,
    remotePath: "",
    sync: SYNC_MODE.BOTH,
    inc: BOOLEAN.NO,
    css: CONFLICT.SMART,
    dss: DELETE_STRATEGY.LOGICAL,
    feq: FREQUENCY.REALTIME,
    feqQty: 0,
    feqUom: 0,
    autoClean: false,
    keepDays: 30,
    includeAll: true,
    includeCats: [],
    includeExtsText: "",
    includeDocsText: "",
    includeDirsText: "",
    excludeCats: [],
    excludeExtsText: "tmp;temp;swp;log;lnk",
    excludeDocsText: "",
    excludeDirsText: "",
    minSizeEnabled: false,
    minSizeValue: 0,
    minSizeUnit: 1024,
    maxSizeEnabled: false,
    maxSizeValue: 0,
    maxSizeUnit: 1048576,
  };
}

function folderToForm(item) {
  const min = splitSize(item.minSize, 1024);
  const max = splitSize(item.maxSize, 1048576);

  return {
    id: item.id,
    name: item.name,
    localPath: item.localPath,
    remoteNode: item.remoteNode,
    remotePath: item.remotePath || "",
    sync: item.sync || SYNC_MODE.BOTH,
    inc: item.inc || BOOLEAN.NO,
    css: item.css ?? CONFLICT.SMART,
    dss: item.dss || DELETE_STRATEGY.LOGICAL,
    feq: item.feq ?? FREQUENCY.REALTIME,
    feqQty: item.feqQty ?? 0,
    feqUom: item.feqUom ?? 0,
    autoClean: item.autoClean === BOOLEAN.YES,
    keepDays: item.keepDays || 30,
    includeAll: item.includeAll === BOOLEAN.YES,
    includeCats: [...(item.includeCats ?? [])],
    includeExtsText: (item.includeExts ?? []).join(";"),
    includeDocsText: (item.includeDocs ?? []).join(";"),
    includeDirsText: (item.includeDirs ?? []).join(";"),
    excludeCats: [...(item.excludeCats ?? [])],
    excludeExtsText: (item.excludeExts ?? []).join(";"),
    excludeDocsText: (item.excludeDocs ?? []).join(";"),
    excludeDirsText: (item.excludeDirs ?? []).join(";"),
    minSizeEnabled: Number(item.minSize) > 0,
    minSizeValue: min.value,
    minSizeUnit: min.unit,
    maxSizeEnabled: Number(item.maxSize) > 0,
    maxSizeValue: max.value,
    maxSizeUnit: max.unit,
  };
}

function close() {
  if (!busy.value && !pickerOpen.value && !remoteOpen.value) {
    emit("close");
  }
}

function suggestRemotePath(force = false) {
  const current = form.value;
  // 编辑已有配置时，仅在切换远端节点时重新生成，避免覆盖手工选择的路径。
  if (current.id && !force) {
    return;
  }

  // 相册数据源没有目录名，用配置名生成远端路径。
  const name = current.localPath.trim().startsWith("media://")
    ? current.name.trim()
    : folderName(current.localPath);
  if (!name) {
    return;
  }

  if (current.remoteNode === REMOTE_NODE.DEVICE) {
    current.remotePath = props.terminalCodes
      ? `/Devices/${props.terminalCodes}/${name}`
      : `/Devices/${name}`;
  } else if (current.remoteNode === REMOTE_NODE.SECRET) {
    current.remotePath = `/Secret/${name}`;
  } else {
    current.remotePath = `/Public/${name}`;
  }
}

function setNode(node) {
  form.value.remoteNode = node;
  suggestRemotePath(true);
}

function toggleCat(field, value) {
  const list = form.value[field];
  const index = list.indexOf(value);
  if (index >= 0) {
    list.splice(index, 1);
  } else {
    list.push(value);
  }
}

function validate() {
  const current = form.value;
  if (!current.localPath.trim()) {
    return t("sync.folders.validation.localDir");
  }
  if (!(current.sync >= SYNC_MODE.UPLOAD && current.sync <= SYNC_MODE.BOTH)) {
    return t("sync.folders.validation.direction");
  }
  if (!(current.inc >= BOOLEAN.NO && current.inc <= BOOLEAN.YES)) {
    return t("sync.folders.validation.policy");
  }
  if (mediaSource.value && current.sync !== SYNC_MODE.UPLOAD) {
    return t("sync.folders.albumUploadOnly");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.dss >= DELETE_STRATEGY.SKIP && current.dss <= DELETE_STRATEGY.PHYSICAL)
  ) {
    return t("sync.folders.validation.deletePolicy");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.css >= CONFLICT.TIME_FIRST && current.css <= CONFLICT.SMART)
  ) {
    return t("sync.folders.validation.conflictPolicy");
  }
  if (
    (current.feq === FREQUENCY.INTERVAL || current.feq === FREQUENCY.AT) &&
    (!(Number(current.feqQty) >= 1) ||
      !(current.feqUom >= FREQUENCY_UNIT.SECOND &&
        current.feqUom <= FREQUENCY_UNIT.DAY))
  ) {
    return t("sync.folders.validation.interval");
  }
  if (
    !current.includeAll &&
    current.includeCats.length === 0 &&
    splitList(current.includeExtsText).length === 0 &&
    splitList(current.includeDocsText).length === 0 &&
    splitList(current.includeDirsText).length === 0
  ) {
    return t("sync.folders.validation.includeType");
  }

  return "";
}

async function save() {
  if (busy.value) {
    return;
  }

  if (running.value) {
    editorError.value = t("sync.folders.runningLocked");
    return;
  }

  const message = validate();
  if (message) {
    editorError.value = message;
    return;
  }

  const current = form.value;
  busy.value = true;
  editorError.value = "";

  try {
    await syncFolderSave({
      id: current.id,
      name: current.name,
      localPath: current.localPath.trim(),
      remoteNode: current.remoteNode,
      remotePath: current.remotePath.trim(),
      sync: current.sync,
      // 双向同步固定全量：即使表单残留增量历史值也不提交。
      inc: current.sync === SYNC_MODE.BOTH ? BOOLEAN.NO : current.inc,
      css: current.css ?? CONFLICT.SMART,
      dss: current.dss,
      feq: current.feq,
      feqQty: Number(current.feqQty) || 0,
      feqUom: Number(current.feqUom) || 0,
      // 条件不满足时开关虽被禁用，历史值仍可能留在表单里，不能继续提交。
      autoClean: keepDaysEnabled.value && current.autoClean ? BOOLEAN.YES : BOOLEAN.NO,
      keepDays: keepDaysEnabled.value ? Number(current.keepDays) || 0 : 0,
      includeAll: current.includeAll ? BOOLEAN.YES : BOOLEAN.NO,
      includeCats: [...current.includeCats],
      includeExts: splitList(current.includeExtsText),
      includeDocs: splitList(current.includeDocsText),
      includeDirs: splitList(current.includeDirsText),
      excludeCats: [...current.excludeCats],
      excludeExts: splitList(current.excludeExtsText),
      excludeDocs: splitList(current.excludeDocsText),
      excludeDirs: splitList(current.excludeDirsText),
      minSize: bytesOf(current.minSizeEnabled, current.minSizeValue, current.minSizeUnit),
      maxSize: bytesOf(current.maxSizeEnabled, current.maxSizeValue, current.maxSizeUnit),
    });
    emit("saved");
  } catch (e) {
    editorError.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function remove() {
  if (!deleting.value || busy.value) {
    return;
  }

  busy.value = true;
  editorError.value = "";

  try {
    await syncFolderDelete(deleting.value.id);
    deleting.value = null;
    emit("deleted");
  } catch (e) {
    // 删除确认盖在全屏编辑页之上，失败时收起确认并回到编辑页提示
    editorError.value = errorText(e);
    deleting.value = null;
  } finally {
    busy.value = false;
  }
}

function askDelete() {
  if (!form.value.id || running.value) {
    return;
  }
  editorError.value = "";
  deleting.value = {
    id: form.value.id,
    name: form.value.name || form.value.localPath,
  };
}

async function openPicker() {
  pickerOpen.value = true;
  await loadRoots();
  // 未填写本地路径时，open("") 由后端回落到用户主目录（Android 为 /storage/emulated/0）
  await openDir(form.value.localPath.trim());
}

function chooseDir() {
  if (pickerPath.value) {
    form.value.localPath = pickerPath.value;
    suggestRemotePath();
  }
  pickerOpen.value = false;
}

async function openRemotePicker() {
  remoteOpen.value = true;
  remoteError.value = "";
  remoteSelected.value = null;
  remoteSpace.value = SPACES[form.value.remoteNode] ?? "public";
  remoteStack.value = [{ id: "", name: "", path: "" }];
  await loadRemote("");
}

async function loadRemote(dirId) {
  remoteLoading.value = true;
  remoteError.value = "";
  remoteSelected.value = null;

  try {
    const result = await remoteList(remoteSpace.value, dirId, 1, PAGE.REMOTE_LIMIT, "");
    remoteItems.value = (result.items ?? []).filter((item) => item.type === FILE_TYPE.DIR);
  } catch (e) {
    remoteItems.value = [];
    remoteError.value = errorText(e);
  } finally {
    remoteLoading.value = false;
  }
}

function selectRemote(item) {
  remoteSelected.value = item;
}

function enterRemote(item) {
  remoteStack.value.push({ id: item.id, name: item.name, path: item.path });
  loadRemote(item.id);
}

function goRemote(index) {
  if (index >= remoteStack.value.length - 1) {
    return;
  }

  remoteStack.value = remoteStack.value.slice(0, index + 1);
  loadRemote(remoteStack.value[remoteStack.value.length - 1].id);
}

function chooseRemotePath() {
  const path = remoteSelected.value?.path || remoteCurrentPath.value;
  if (!path) {
    remoteError.value = t("sync.folders.invalidRemoteDir");
    return;
  }

  form.value.remotePath = path;
  remoteOpen.value = false;
}
</script>

<template>
  <div class="dialog-mask" :class="{ 'editor-mask-full': mobile }"
    @click.self="!mobile && close()">
    <div class="dialog editor-dialog" :class="{ 'editor-full': mobile }">
      <div class="editor-bar">
        <button
          v-if="mobile"
          type="button"
          class="editor-back"
          :aria-label="$t('common.back')"
          @click="close"
        >
          <AppIcon name="arrow-back" />
        </button>
        <h3 class="dialog-title">
          {{ form.id ? $t("sync.folders.editTitle") : $t("sync.folders.createTitle") }}
        </h3>
        <button
          v-if="mobile && form.id"
          type="button"
          class="editor-delete"
          :disabled="busy || running"
          :aria-label="$t('common.delete')"
          @click="askDelete"
        >
          <AppIcon name="trash" />
        </button>
      </div>

      <div class="tabs">
        <button
          v-for="tab in TABS"
          :key="tab.key"
          type="button"
          class="tab"
          :class="{ active: activeTab === tab.key }"
          @click="activeTab = tab.key"
        >
          {{ $t(tab.label) }}
        </button>
      </div>

      <div class="dialog-body">
        <div v-if="running && (mobile || !editorError)" class="notice">
          {{ $t("sync.folders.runningLocked") }}
        </div>

        <template v-if="activeTab === 'basic'">
          <div class="form-row">
            <label>{{ $t("common.name") }}</label>
            <input
              v-model="form.name"
              class="input"
              :placeholder="$t('sync.folders.namePlaceholder')"
            />
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.localDir") }}</label>
            <div class="path-row">
              <input
                v-model="form.localPath"
                class="input"
                :placeholder="$t('sync.folders.localPathPlaceholder')"
                @blur="suggestRemotePath()"
              />
              <button
                v-if="!mediaSource"
                type="button"
                class="btn"
                :disabled="busy"
                @click="openPicker"
              >
                {{ $t("sync.folders.choose") }}
              </button>
            </div>
            <!-- <div v-if="mobile && !mediaSource" class="album-row">
              <button type="button" class="btn" :disabled="busy" @click="chooseAlbum">
                {{ $t("sync.folders.useAlbum") }}
              </button>
            </div> -->
            <span v-if="mediaSource" class="hint">{{ albumHint }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.remoteNode") }}</label>
            <div class="seg">
              <button
                v-for="node in NODES"
                :key="node.value"
                type="button"
                class="seg-item"
                :class="{ active: form.remoteNode === node.value }"
                @click="setNode(node.value)"
              >
                {{ $t(node.label) }}
              </button>
            </div>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.remotePath") }}</label>
            <div class="path-row">
              <input
                v-model="form.remotePath"
                class="input"
                :placeholder="$t('sync.folders.remotePathPlaceholder')"
              />
              <button type="button" class="btn" :disabled="busy" @click="openRemotePicker">
                {{ $t("sync.folders.choose") }}
              </button>
            </div>
            <span class="hint">{{ $t("sync.folders.remotePathHint") }}</span>
          </div>
        </template>

        <template v-else-if="activeTab === 'policy'">
          <div class="form-row">
            <label>{{ $t("sync.folders.syncDirection") }}</label>
            <select v-model.number="form.sync" class="select" :disabled="mediaSource">
              <option v-for="item in SYNC_OPTIONS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
            <span v-if="mediaSource" class="hint">{{ $t("sync.folders.albumUploadOnly") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.syncPolicy") }}</label>
            <select v-model.number="form.inc" class="select" :disabled="incDisabled">
              <option v-for="item in INC_OPTIONS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
            <span v-if="incDisabled" class="hint">{{ $t("sync.folders.twoWayFullOnly") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.deletePolicy") }}</label>
            <select v-model.number="form.dss" class="select" :disabled="form.sync === SYNC_MODE.UPLOAD">
              <option v-for="item in DSS_OPTIONS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
            <span class="hint">{{ $t("sync.folders.deletePolicyHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.conflictPolicy") }}</label>
            <select v-model.number="form.css" class="select" :disabled="form.sync === SYNC_MODE.UPLOAD">
              <option v-for="item in CSS_OPTIONS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </select>
            <span class="hint">{{ $t("sync.folders.conflictPolicyHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.frequency") }}</label>
            <div class="inline-row">
              <select v-model.number="form.feq" class="select">
                <option v-for="item in FEQ_OPTIONS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
              <input
                v-model.number="form.feqQty"
                class="input size-input"
                type="number"
                min="1"
                max="366"
                :disabled="form.feq !== FREQUENCY.INTERVAL && form.feq !== FREQUENCY.AT"
              />
              <select
                v-model.number="form.feqUom"
                class="select size-unit"
                :disabled="form.feq !== FREQUENCY.INTERVAL && form.feq !== FREQUENCY.AT"
              >
                <option v-for="item in FEQ_UNITS" :key="item.value" :value="item.value">
                  {{ $t(item.label) }}
                </option>
              </select>
            </div>
          </div>

          <div class="form-row">
            <label class="checkbox">
              <input
                v-model="form.autoClean"
                type="checkbox"
                :disabled="!keepDaysEnabled"
              />
              {{ $t("sync.folders.keepEnabled") }}
            </label>
            <div class="inline-row">
              <input
                v-model.number="form.keepDays"
                class="input size-input"
                type="number"
                min="1"
                max="365"
                :disabled="!keepDaysEnabled || !form.autoClean"
              />
              <span class="hint">{{ $t("sync.unit.day") }}</span>
            </div>
            <span class="hint">{{ $t("sync.folders.keepHint") }}</span>
          </div>
        </template>

        <template v-else-if="activeTab === 'include'">
          <div class="form-row">
            <label class="checkbox">
              <input v-model="form.includeAll" type="checkbox" />
              {{ $t("sync.folders.includeAll") }}
            </label>
            <span class="hint">{{ $t("sync.folders.includeAllHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.fileCategories") }}</label>
            <div class="checks">
              <label
                v-for="cat in CATS"
                :key="cat.value"
                class="checkbox"
                :class="{ disabled: form.includeAll }"
              >
                <input
                  type="checkbox"
                  :checked="form.includeCats.includes(cat.value)"
                  :disabled="form.includeAll"
                  @change="toggleCat('includeCats', cat.value)"
                />
                {{ $t(cat.label) }}
              </label>
            </div>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.customExts") }}</label>
            <input
              v-model="form.includeExtsText"
              class="input"
              :disabled="form.includeAll"
              :placeholder="$t('sync.folders.extsPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.extsHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.includeNames") }}</label>
            <input
              v-model="form.includeDocsText"
              class="input"
              :disabled="form.includeAll"
              :placeholder="$t('sync.folders.includeNamesPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.includeNamesHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.includeDirs") }}</label>
            <input
              v-model="form.includeDirsText"
              class="input"
              :disabled="form.includeAll"
              :placeholder="$t('sync.folders.includeDirsPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.dirsHint") }}</span>
          </div>
        </template>

        <template v-else>
          <div class="form-row">
            <label>{{ $t("sync.folders.excludeExts") }}</label>
            <input
              v-model="form.excludeExtsText"
              class="input"
              :placeholder="$t('sync.folders.excludeExtsPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.extsHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.excludeNames") }}</label>
            <input
              v-model="form.excludeDocsText"
              class="input"
              :placeholder="$t('sync.folders.excludeNamesPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.excludeNamesHint") }}</span>
          </div>

          <div class="form-row">
            <label>{{ $t("sync.folders.excludeDirs") }}</label>
            <input
              v-model="form.excludeDirsText"
              class="input"
              :placeholder="$t('sync.folders.excludeDirsPlaceholder')"
            />
            <span class="hint">{{ $t("sync.folders.dirsHint") }}</span>
          </div>

          <div class="form-row">
            <label class="checkbox">
              <input v-model="form.minSizeEnabled" type="checkbox" />
              {{ $t("sync.folders.minSize") }}
            </label>
            <div class="inline-row">
              <input
                v-model.number="form.minSizeValue"
                class="input size-input"
                type="number"
                min="0"
                :disabled="!form.minSizeEnabled"
              />
              <select
                v-model.number="form.minSizeUnit"
                class="select size-unit"
                :disabled="!form.minSizeEnabled"
              >
                <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                  {{ unit.label }}
                </option>
              </select>
            </div>
          </div>

          <div class="form-row">
            <label class="checkbox">
              <input v-model="form.maxSizeEnabled" type="checkbox" />
              {{ $t("sync.folders.maxSize") }}
            </label>
            <div class="inline-row">
              <input
                v-model.number="form.maxSizeValue"
                class="input size-input"
                type="number"
                min="0"
                :disabled="!form.maxSizeEnabled"
              />
              <select
                v-model.number="form.maxSizeUnit"
                class="select size-unit"
                :disabled="!form.maxSizeEnabled"
              >
                <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                  {{ unit.label }}
                </option>
              </select>
            </div>
          </div>
        </template>
      </div>

      <div class="dialog-actions">
        <button v-if="!mobile" type="button" class="btn" :disabled="busy" @click="close">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-primary" :disabled="busy || running" :loading="busy || running" :aria-busy="busy || running" @click="save">
          {{ $t("common.save") }}
        </button>
      </div>
    </div>
  </div>

  <div v-if="deleting" class="dialog-mask confirm-mask" @click.self="deleting = null">
    <div class="dialog">
      <h3 class="dialog-title">{{ $t("sync.folders.deleteTitle") }}</h3>
      <p class="dialog-text">
        {{ $t("sync.folders.deleteConfirm", { name: deleting.name }) }}
      </p>
      <div class="dialog-actions">
        <button type="button" class="btn" :disabled="busy" @click="deleting = null">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-danger" :disabled="busy" @click="remove">
          {{ $t("common.delete") }}
        </button>
      </div>
    </div>
  </div>

  <div v-if="pickerOpen" class="dialog-mask picker-mask">
    <div class="dialog picker-dialog">
      <h3 class="dialog-title">{{ $t("sync.folders.pickLocalTitle") }}</h3>

      <!-- 存储卷切换：桌面端为磁盘盘符，移动端为内部存储 / 外置卡，当前卷高亮 -->
      <div class="picker-toolbar">
        <div class="drive-list">
          <button
            v-for="root in roots"
            :key="root"
            type="button"
            class="chip"
            :class="{ active: isPickerRoot(root) }"
            @click="openDir(root)"
          >
            {{ rootLabel(root) }}
          </button>
        </div>
      </div>

      <div class="picker-pathbar">
        <p class="path" :title="pickerPath">{{ pickerPath || "—" }}</p>
        <button
          type="button"
          class="chip picker-up"
          :disabled="!canGoUp"
          @click="goUp"
        >
          {{ $t("common.up") }}
        </button>
      </div>
      <div class="picker-list">
        <p v-if="pickerLoading" class="picker-empty">{{ $t("common.loading") }}</p>
        <p v-else-if="pickerDirs.length === 0" class="picker-empty">
          {{ $t("sync.folders.noSubdirs") }}
        </p>
        <button
          v-for="entry in pickerDirs"
          :key="entry.path"
          type="button"
          class="picker-item"
          @dblclick="enterDir(entry)"
          @click="enterDir(entry)"
        >
          <span class="file-mark dir">D</span>
          <span class="file-name">{{ entry.name }}</span>
        </button>
      </div>

      <div class="dialog-actions">
        <button type="button" class="btn" @click="pickerOpen = false">
          {{ $t("common.cancel") }}
        </button>
        <button type="button" class="btn btn-primary" :disabled="!pickerPath" @click="chooseDir">
          {{ $t("sync.folders.chooseThis") }}
        </button>
      </div>
    </div>
  </div>

  <div v-if="remoteOpen" class="dialog-mask picker-mask">
    <div class="dialog picker-dialog">
      <h3 class="dialog-title">{{ $t("sync.folders.pickRemoteTitle") }}</h3>

      <div class="crumbs">
        <template v-for="(node, index) in remoteStack" :key="node.id || 'root'">
          <button
            type="button"
            class="crumb"
            :class="{ current: index === remoteStack.length - 1 }"
            @click="goRemote(index)"
          >
            {{ index === 0 ? $t("sync.folders.rootDir") : node.name }}
          </button>
          <span v-if="index < remoteStack.length - 1" class="crumb-sep">/</span>
        </template>
      </div>

      <p class="path" :title="remoteCurrentPath">{{ remoteCurrentPath || "/" }}</p>
      <div class="picker-list">
        <p v-if="remoteLoading" class="picker-empty">{{ $t("common.loading") }}</p>
        <p v-else-if="remoteItems.length === 0" class="picker-empty">
          {{ $t("sync.folders.noSubdirs") }}
        </p>
        <button
          v-for="entry in remoteItems"
          :key="entry.id"
          type="button"
          class="picker-item"
          :class="{ active: remoteSelected?.id === entry.id }"
          @click="selectRemote(entry)"
          @dblclick="enterRemote(entry)"
        >
          <span class="file-mark dir">D</span>
          <span class="file-name">{{ entry.name }}</span>
        </button>
      </div>

      <div class="dialog-actions">
        <button type="button" class="btn" @click="remoteOpen = false">
          {{ $t("common.cancel") }}
        </button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="!remoteSelected && !remoteCurrentPath"
          @click="chooseRemotePath"
        >
          {{ $t("sync.folders.chooseThis") }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.editor-dialog {
  width: 620px;
  max-height: 88vh;
  display: flex;
  flex-direction: column;
}

.dialog-body {
  padding: 12px 2px;
  overflow: auto;
  flex: 1;
}

.form-row {
  margin-bottom: 12px;
}

.hint {
  font-size: 12px;
  color: var(--muted);
}

.album-row {
  margin-top: 8px;
}

.seg {
  display: inline-flex;
  border: 1px solid var(--border);
  border-radius: 6px;
  overflow: hidden;
}

.seg-item {
  padding: 6px 14px;
  border: 0;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 13px;
  cursor: pointer;
}

.seg-item + .seg-item {
  border-left: 1px solid var(--border);
}

.seg-item.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
}

.tabs {
  display: flex;
  gap: 4px;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--border);
}

.tab {
  padding: 6px 12px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-soft);
  font-size: 13px;
  cursor: pointer;
}

.tab:hover {
  background: var(--hover);
}

.tab.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
  font-weight: 600;
}

.inline-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.size-input {
  width: 120px;
}

.size-unit {
  width: 84px;
}

.checks {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
}

.checkbox.disabled {
  color: var(--muted);
  cursor: not-allowed;
}

.picker-mask {
  z-index: 80;
}

.confirm-mask {
  z-index: 90;
}

.picker-dialog {
  width: 520px;
  display: flex;
  flex-direction: column;
}

.picker-toolbar {
  display: flex;
  justify-content: space-between;
  gap: 8px;
}

.drive-list {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

/* 当前路径与「上级」同行，路径占满剩余宽度，按钮靠右 */
.picker-pathbar {
  display: flex;
  align-items: center;
  gap: 8px;
}

.picker-pathbar .path {
  flex: 1;
  min-width: 0;
}

.picker-up {
  flex: none;
}

.picker-up:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.picker-up:disabled:hover {
  border-color: var(--border);
  color: var(--text-soft);
}

.path {
  margin: 8px 0;
  font-size: 12px;
  color: var(--text-soft);
  word-break: break-all;
}

.picker-list {
  height: 260px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: 6px;
}

.picker-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  background: transparent;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.picker-item:hover {
  background: var(--hover);
}

.picker-item.active {
  background: var(--accent-soft, #e8f0fe);
  color: var(--accent);
}

.picker-empty {
  margin: 0;
  padding: 16px;
  font-size: 13px;
  color: var(--muted);
  text-align: center;
}

@media (max-width: 640px) {
  .editor-dialog,
  .picker-dialog {
    width: calc(100vw - 24px);
    max-height: 90vh;
  }

  .tabs {
    flex: none;
    overflow-x: auto;
  }

  .tab {
    flex: none;
  }

  .picker-list {
    height: 44vh;
  }
}

/* 移动端全屏编辑，结构对齐原生 CfgFolderActivity：蓝色顶栏 + 标签栏 + 底部保存 */
.editor-mask-full {
  z-index: 70;
  background: var(--bg);
}

.editor-full {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  max-width: none;
  max-height: none;
  padding: 0;
  padding-top: var(--inset-top);
  border-radius: 0;
  background: var(--bg);
}

.editor-full .editor-bar {
  display: flex;
  flex: none;
  align-items: center;
  height: 56px;
  padding: 0 4px;
  background: var(--brand);
}

.editor-full .dialog-title {
  flex: 1;
  min-width: 0;
  margin: 0;
  padding: 0 4px;
  overflow: hidden;
  color: #ffffff;
  font-size: 18px;
  font-weight: 500;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.editor-full .editor-back,
.editor-full .editor-delete {
  display: inline-flex;
  flex: none;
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

.editor-full .editor-back svg,
.editor-full .editor-delete svg {
  width: 22px;
  height: 22px;
}

.editor-full .editor-back:active,
.editor-full .editor-delete:active {
  background: rgba(255, 255, 255, 0.16);
}

.editor-full .editor-delete:disabled {
  opacity: 0.5;
}

.editor-full .tabs {
  flex: none;
  gap: 0;
  padding: 0 4px;
  overflow-x: auto;
  border-bottom: 0;
  background: var(--brand);
}

.editor-full .tab {
  flex: none;
  height: 40px;
  padding: 0 12px;
  border-radius: 0;
  border-bottom: 2px solid transparent;
  color: rgba(255, 255, 255, 0.75);
  font-size: 13px;
}

.editor-full .tab:hover {
  background: transparent;
  color: #ffffff;
}

.editor-full .tab.active {
  border-bottom-color: #ffffff;
  background: transparent;
  color: #ffffff;
}

.editor-full .dialog-body {
  min-height: 0;
  padding: 12px 14px;
  background: var(--panel);
}

.editor-full .dialog-actions {
  flex: none;
  gap: 8px;
  margin-top: 0;
  padding: 10px 12px calc(10px + var(--inset-bottom));
  border-top: 1px solid var(--border);
  background: var(--panel);
}
</style>
