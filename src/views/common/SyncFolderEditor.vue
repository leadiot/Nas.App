<!--
 * 同步目录编辑内容：只负责编辑内容的布局交互（标签页 / 表单 / 保存 / 目录选择器）。
 * 不持有窗口骨架，也不做平台判断；桌面端由 ScDialog、移动端由 ScFullscreenDialog
 * 各自包装，标题、返回、appbar 工具按钮与关闭语义归包装方。
 -->
<script setup>
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import ScBreadcrumb from "@/components/ScBreadcrumb.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInput from "@/components/ScInput.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import ScTabs from "@/components/ScTabs.vue";
import { computed, nextTick, onMounted, ref, watch } from "vue";
import {
  mediaAccessStatus,
  mediaRequestAccess,
  remoteList,
  syncFolderDelete,
  syncFolderSave,
  syncRuleImport,
  syncRuleList,
  syncRuleSave,
} from "@/api";
import { useLocalBrowser } from "@/composables/useLocalBrowser";
import { buildDirRule, escapeRuleLiteral, insertRuleBlock } from "@/composables/syncRuleText";
import { t } from "@/i18n";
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
import {
  DEFAULT_EXCLUDE_DOCS,
  DEFAULT_EXCLUDE_EXTS,
  FILE_KIND_EXTS,
} from "@/views/common/syncDefaults";

const props = defineProps({
  folder: { type: Object, default: null },
  status: { type: Object, default: null },
  terminalCodes: { type: String, default: "" },
});

const emit = defineEmits(["close", "saved", "deleted"]);

// ScSegmented 的 items 契约（key / labelKey），与 TABS 一致。
// 新建同步目录只支持「设备 / 公共」两个远端节点。
const NODES = [
  { key: REMOTE_NODE.DEVICE, labelKey: "sync.node.devices" },
  { key: REMOTE_NODE.PUBLIC, labelKey: "common.space.public" },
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
  { value: FREQUENCY_UNIT.WEEK, label: "sync.unit.week" },
  { value: FREQUENCY_UNIT.MONTH, label: "sync.unit.month" },
  { value: FREQUENCY_UNIT.QUARTER, label: "sync.unit.quarter" },
  { value: FREQUENCY_UNIT.YEAR, label: "sync.unit.year" },
];

const SIZE_UNITS = [
  { value: 1, label: "B" },
  { value: 1024, label: "KB" },
  { value: 1048576, label: "MB" },
  { value: 1073741824, label: "GB" },
];

// 新建目录的默认排除项改为规则表文本，旧字段不再参与运行。
// 注释按当前语言写入，解析器会跳过 # 开头的行。
function defaultRules() {
  const exts = DEFAULT_EXCLUDE_EXTS.split(";")
    .map((ext) => ext.trim().replace(/^\./, ""))
    .filter(Boolean);
  const tempExts = new Set(["tmp", "temp", "swp", "lnk"]);
  const logExts = new Set(["log"]);
  const asRule = (ext) => `*.${ext}`;

  const groups = [
    { title: t("common.type.temp"), lines: exts.filter((ext) => tempExts.has(ext)).map(asRule) },
    { title: t("common.type.logs"), lines: exts.filter((ext) => logExts.has(ext)).map(asRule) },
    {
      title: t("sync.folders.defaultRules.system"),
      lines: [
        ...exts.filter((ext) => !tempExts.has(ext) && !logExts.has(ext)).map(asRule),
        ...DEFAULT_EXCLUDE_DOCS.split(";").filter(Boolean),
      ],
    },
  ];

  return groups
    .filter((group) => group.lines.length)
    .map((group) => [`# ${group.title}`, ...group.lines].join("\n"))
    .join("\n\n");
}

const TABS = [
  { key: "basic", labelKey: "sync.tab.basic" },
  { key: "policy", labelKey: "sync.folders.syncPolicy" },
  { key: "rules", labelKey: "sync.tab.rules" },
];

const ASSISTANT_MODES = [
  { key: "include", labelKey: "sync.folders.rulesAssistant.include" },
  { key: "exclude", labelKey: "sync.folders.rulesAssistant.exclude" },
];

const ASSISTANT_TARGETS = [
  { key: "kind", labelKey: "sync.folders.rulesAssistant.kind" },
  { key: "ext", labelKey: "sync.folders.rulesAssistant.ext" },
  { key: "dir", labelKey: "sync.folders.rulesAssistant.dir" },
  { key: "name", labelKey: "sync.folders.rulesAssistant.name" },
];

const ASSISTANT_CATS = [
  { value: FILE_KIND.IMAGE, label: "sync.cat.image" },
  { value: FILE_KIND.AUDIO, label: "common.type.audio" },
  { value: FILE_KIND.VIDEO, label: "common.type.video" },
  { value: FILE_KIND.TEXT, label: "common.type.text" },
  { value: FILE_KIND.CODE, label: "common.type.code" },
  { value: FILE_KIND.OFFICE, label: "sync.cat.office" },
  { value: FILE_KIND.ARCHIVE, label: "sync.cat.archive" },
  { value: FILE_KIND.LOGS, label: "common.type.logs" },
  { value: FILE_KIND.BACKUP, label: "common.type.backup" },
  { value: FILE_KIND.TEMP, label: "common.type.temp" },
];

const RULES_HELP_SYNTAX = [
  "sync.folders.rulesHelp.syntax.star",
  "sync.folders.rulesHelp.syntax.doubleStar",
  "sync.folders.rulesHelp.syntax.question",
  "sync.folders.rulesHelp.syntax.class",
  "sync.folders.rulesHelp.syntax.negate",
  "sync.folders.rulesHelp.syntax.dir",
  "sync.folders.rulesHelp.syntax.anchor",
  "sync.folders.rulesHelp.syntax.escape",
];

const RULES_HELP_EXAMPLES = [
  {
    labelKey: "sync.folders.rulesHelp.example.includeImages",
    codeKey: "sync.folders.rulesHelp.example.includeImagesCode",
  },
  {
    labelKey: "sync.folders.rulesHelp.example.includeDir",
    codeKey: "sync.folders.rulesHelp.example.includeDirCode",
  },
  {
    labelKey: "sync.folders.rulesHelp.example.exclude",
    codeKey: "sync.folders.rulesHelp.example.excludeCode",
  },
];

const RULES_HELP_NOTICES = [
  "sync.folders.rulesHelp.notice.hidden",
  "sync.folders.rulesHelp.notice.size",
  "sync.folders.rulesHelp.notice.apply",
];

/** 相册数据源标识，与 Rust 侧 media::MEDIA_SCHEME 保持一致。 */
const MEDIA_PATH = "media://external_primary";

const busy = ref(false);
const editorError = ref("");
const activeTab = ref("basic");
const deleting = ref(null);
const albumAccess = ref(null);

const rulesHelpOpen = ref(false);
const rulesTextarea = ref(null);
const rulesCursor = ref(null);
const assistantOpen = ref(false);
const assistantMode = ref("include");
const assistantTarget = ref("kind");
const assistantKinds = ref([]);
const assistantExts = ref("");
const assistantDirs = ref("");
const assistantNames = ref("");
const assistantError = ref("");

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

// 目录选择弹窗保留完整层级、不折叠（任意一级均可点击回跳）
const remoteCrumbItems = computed(() => remoteStack.value.map((node, index) => ({
  label: index === 0 ? t("common.space.root") : node.name,
  index,
  current: index === remoteStack.value.length - 1,
})));

usePageToast({ editorError, pickerError, remoteError });

const form = ref(props.folder ? folderToForm(props.folder) : emptyEditor());

// 编辑存量私密节点目录时补出该选项，避免分段控件无选中；新建时不会出现。
const nodeItems = computed(() =>
  form.value.remoteNode === REMOTE_NODE.SECRET
    ? [...NODES, { key: REMOTE_NODE.SECRET, labelKey: "common.space.secret" }]
    : NODES,
);

// 仅公共节点允许通过选择按钮挑选远端路径；输入框始终只读，
// 设备 / 私密节点的远端路径由本地目录与节点自动生成，不允许手工修改。
const remotePathSelectable = computed(
  () => form.value.remoteNode === REMOTE_NODE.PUBLIC,
);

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

// 设备节点远端路径只读：本地目录每次变化都重新计算，不依赖各入口手动调用。
// 不做 immediate，避免打开编辑对话框时覆盖存量路径。
watch(
  () => form.value.localPath,
  () => {
    if (form.value.remoteNode === REMOTE_NODE.DEVICE) {
      suggestRemotePath(true);
    }
  },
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
  if (props.folder?.id) {
    try {
      form.value.rules = await syncRuleList(String(props.folder.id));
    } catch {
      form.value.rules = "";
    }
  }
  if (!mediaSource.value) {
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

async function importRules() {
  const path = await openFileDialog({
    multiple: false,
    filters: [{ name: "规则文本", extensions: ["txt", "ignore", "md"] }],
  });
  if (typeof path !== "string" || !path) {
    return;
  }
  try {
    form.value.rules = await syncRuleImport(path);
  } catch (e) {
    editorError.value = errorText(e);
  }
}

function rememberRulesCursor(event) {
  const input = event.target;
  if (typeof input.selectionEnd === "number") {
    rulesCursor.value = input.selectionEnd;
  }
}

function splitAssistantList(text) {
  return String(text ?? "")
    .split(/[;；,，\n]/)
    .map((part) => part.trim())
    .filter(Boolean);
}

function toggleAssistantKind(value) {
  const index = assistantKinds.value.indexOf(value);
  if (index >= 0) {
    assistantKinds.value.splice(index, 1);
  } else {
    assistantKinds.value.push(value);
  }
}

function openAssistant() {
  assistantError.value = "";
  assistantOpen.value = true;
}

function assistantComment() {
  const mode = t(ASSISTANT_MODES.find((item) => item.key === assistantMode.value)?.labelKey ?? "");
  const target = t(ASSISTANT_TARGETS.find((item) => item.key === assistantTarget.value)?.labelKey ?? "");
  let detail = "";

  if (assistantTarget.value === "kind") {
    detail = assistantKinds.value
      .map((value) => t(ASSISTANT_CATS.find((cat) => cat.value === value)?.label ?? ""))
      .filter(Boolean)
      .join("、");
  } else if (assistantTarget.value === "ext") {
    detail = splitAssistantList(assistantExts.value)
      .map((ext) => ext.replace(/^\./, ""))
      .join(", ");
  } else if (assistantTarget.value === "dir") {
    detail = splitAssistantList(assistantDirs.value).join(", ");
  } else {
    detail = splitAssistantList(assistantNames.value).join(", ");
  }

  return `# ${t("sync.folders.rulesAssistant.comment", { mode, target, detail })}`;
}

function generateRules() {
  assistantError.value = "";
  const lines = [];

  if (assistantTarget.value === "kind") {
    for (const cat of assistantKinds.value) {
      for (const ext of FILE_KIND_EXTS[cat] ?? []) {
        lines.push(`*.${ext}`);
      }
    }
  } else if (assistantTarget.value === "ext") {
    for (const raw of splitAssistantList(assistantExts.value)) {
      const ext = raw.replace(/^\./, "");
      if (ext) {
        lines.push(`*.${escapeRuleLiteral(ext)}`);
      }
    }
  } else if (assistantTarget.value === "dir") {
    for (const raw of splitAssistantList(assistantDirs.value)) {
      const rule = buildDirRule(raw);
      if (rule) {
        lines.push(rule);
      }
    }
  } else if (assistantTarget.value === "name") {
    for (const raw of splitAssistantList(assistantNames.value)) {
      const name = escapeRuleLiteral(raw);
      if (name) {
        lines.push(name);
      }
    }
  }

  const unique = [...new Set(lines)];
  if (!unique.length) {
    assistantError.value = t("sync.folders.rulesAssistant.empty");
    return;
  }

  const comment = assistantComment();
  const block = assistantMode.value === "include"
    ? [comment, "*", "!**/", ...unique.map((line) => `!${line}`)].join("\n")
    : [comment, ...unique].join("\n");

  const result = insertRuleBlock(String(form.value.rules ?? ""), block, rulesCursor.value);
  form.value.rules = result.text;
  rulesCursor.value = result.cursor;

  assistantOpen.value = false;
  nextTick(() => {
    const input = rulesTextarea.value;
    if (!input) return;
    input.focus();
    input.setSelectionRange(rulesCursor.value, rulesCursor.value);
  });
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
    feqType: FREQUENCY.REALTIME,
    feqQty: 0,
    feqUnit: 0,
    autoClean: false,
    keepDays: 30,
    minSizeEnabled: false,
    minSizeValue: 0,
    minSizeUnit: 1024,
    maxSizeEnabled: false,
    maxSizeValue: 0,
    maxSizeUnit: 1048576,
    rules: defaultRules(),
    rulesVersion: 0,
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
    feqType: item.feqType ?? FREQUENCY.REALTIME,
    feqQty: item.feqQty ?? 0,
    feqUnit: item.feqUnit ?? 0,
    autoClean: item.autoClean === BOOLEAN.YES,
    keepDays: item.keepDays || 30,
    minSizeEnabled: Number(item.minSize) > 0,
    minSizeValue: min.value,
    minSizeUnit: min.unit,
    maxSizeEnabled: Number(item.maxSize) > 0,
    maxSizeValue: max.value,
    maxSizeUnit: max.unit,
    rules: item.rules || "",
    rulesVersion: Number(item.rulesVersion ?? 0),
  };
}

/**
 * 请求关闭：包装方（返回箭头 / 点遮罩 / 系统返回键）统一走这里，
 * 目录选择器等内部弹层仍打开时先由它们自己消费返回，不直接关闭窗口。
 * 返回是否允许关闭，供包装方在被拦截时恢复自己的 open。
 */
function requestClose() {
  if (busy.value || pickerOpen.value || remoteOpen.value) {
    return false;
  }
  emit("close");
  return true;
}

// 保存按钮由包装方渲染（桌面 ScDialog #actions / 移动端 ScFullscreenDialog #footer），
// 因此把保存动作与忙碌 / 运行中状态一并暴露，按钮的禁用与 loading 与内容保持同步。
defineExpose({ requestClose, askDelete, save, busy, running });

function suggestRemotePath(force = false) {
  const current = form.value;
  // 设备节点路径只读，需随本地目录与终端码实时重算；
  // 公共节点路径由选择器或自动生成，编辑已有配置时仅在切换节点时重新生成，避免覆盖已有路径。
  if (current.id && !force && current.remoteNode !== REMOTE_NODE.DEVICE) {
    return;
  }

  // 相册数据源没有目录名，用配置名生成远端路径。
  const name = current.localPath.trim().startsWith("media://")
    ? current.name.trim()
    : folderName(current.localPath);

  if (current.remoteNode === REMOTE_NODE.DEVICE) {
    // 选到盘符/存储根时没有目录名，仍重算为设备根路径，避免残留旧路径。
    const base = props.terminalCodes ? `/Devices/${props.terminalCodes}` : "/Devices";
    current.remotePath = name ? `${base}/${name}` : base;
    return;
  }
  if (!name) {
    return;
  }

  if (current.remoteNode === REMOTE_NODE.SECRET) {
    current.remotePath = `/Secret/${name}`;
  } else {
    current.remotePath = `/Public/${name}`;
  }
}

function setNode(node) {
  form.value.remoteNode = node;
  suggestRemotePath(true);
}

function validate() {
  const current = form.value;
  if (!current.localPath.trim()) {
    return t("sync.folders.validationLocalDir");
  }
  if (remotePathSelectable.value && !current.remotePath.trim()) {
    return t("sync.folders.invalidRemoteDir");
  }
  if (!(current.sync >= SYNC_MODE.UPLOAD && current.sync <= SYNC_MODE.BOTH)) {
    return t("sync.folders.validationDirection");
  }
  if (!(current.inc >= BOOLEAN.NO && current.inc <= BOOLEAN.YES)) {
    return t("sync.folders.validationPolicy");
  }
  if (mediaSource.value && current.sync !== SYNC_MODE.UPLOAD) {
    return t("sync.folders.albumUploadOnly");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.dss >= DELETE_STRATEGY.SKIP && current.dss <= DELETE_STRATEGY.PHYSICAL)
  ) {
    return t("sync.folders.validationDeletePolicy");
  }
  if (
    (current.sync === SYNC_MODE.DOWNLOAD || current.sync === SYNC_MODE.BOTH) &&
    !(current.css >= CONFLICT.TIME_FIRST && current.css <= CONFLICT.SMART)
  ) {
    return t("sync.folders.validationConflictPolicy");
  }
  if (
    (current.feqType === FREQUENCY.INTERVAL || current.feqType === FREQUENCY.AT) &&
    (!(Number(current.feqQty) >= 1) ||
      !(current.feqUnit >= FREQUENCY_UNIT.SECOND &&
        current.feqUnit <= FREQUENCY_UNIT.YEAR))
  ) {
    return t("sync.folders.validationInterval");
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
  let backedUp = true;

  try {
    const savedId = await syncFolderSave({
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
      feqType: current.feqType,
      feqQty: Number(current.feqQty) || 0,
      feqUnit: Number(current.feqUnit) || 0,
      // 条件不满足时开关虽被禁用，历史值仍可能留在表单里，不能继续提交。
      autoClean: keepDaysEnabled.value && current.autoClean ? BOOLEAN.YES : BOOLEAN.NO,
      keepDays: keepDaysEnabled.value ? Number(current.keepDays) || 0 : 0,
      // 过滤规则统一由规则表承载，旧 include/exclude 字段不再提交。
      includeAll: BOOLEAN.YES,
      includeCats: [],
      includeExts: [],
      includeDocs: [],
      includeDirs: [],
      excludeCats: [],
      excludeExts: [],
      excludeDocs: [],
      excludeDirs: [],
      minSize: bytesOf(current.minSizeEnabled, current.minSizeValue, current.minSizeUnit),
      maxSize: bytesOf(current.maxSizeEnabled, current.maxSizeValue, current.maxSizeUnit),
    });
    const ruleFolderId = current.id ?? savedId;
    if (ruleFolderId) {
      const result = await syncRuleSave(String(ruleFolderId), current.rules || "");
      current.rulesVersion = result.version;
      backedUp = result.backedUp;
    }
    emit("saved", { backedUp });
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
  <div class="sync-editor">
    <ScTabs v-model="activeTab" :items="TABS" />

    <div class="dialog-body">
      <div v-if="running" class="form-row">
        <div class="notice">
          {{ $t("sync.folders.runningLocked") }}
        </div>
      </div>

      <template v-if="activeTab === 'basic'">
        <div class="form-row">
          <label>{{ $t("common.field.name") }}</label>
          <ScInput v-model="form.name" :placeholder="$t('sync.folders.namePlaceholder')" />
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.localDir") }}</label>
          <ScInputGroup class="path-group">
            <ScInput v-model="form.localPath" readonly :placeholder="$t('sync.folders.localPathPlaceholder')" />
            <ScButton v-if="!mediaSource" :disabled="busy" @click="openPicker">
              {{ $t("sync.folders.choose") }}
            </ScButton>
          </ScInputGroup>
          <!-- <div v-if="!mediaSource" class="album-row">
            <ScButton :disabled="busy" @click="chooseAlbum">
              {{ $t("sync.folders.useAlbum") }}
            </ScButton>
          </div> -->
          <span v-if="mediaSource" class="hint">{{ albumHint }}</span>
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.remoteNode") }}</label>
          <ScSegmented v-model="form.remoteNode" :items="nodeItems" :aria-label="$t('sync.folders.remoteNode')"
            @change="setNode" />
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.remotePath") }}</label>
          <ScInputGroup class="path-group">
            <ScInput v-model="form.remotePath" readonly
              :placeholder="$t('sync.folders.remotePathPlaceholder')" />
            <ScButton :disabled="busy || !remotePathSelectable" @click="openRemotePicker">
              {{ $t("sync.folders.choose") }}
            </ScButton>
          </ScInputGroup>
        </div>
      </template>

      <template v-else-if="activeTab === 'policy'">
        <div class="form-row">
          <label>{{ $t("sync.folders.syncDirection") }}</label>
          <ScSelect v-model.number="form.sync" :disabled="mediaSource">
            <option v-for="item in SYNC_OPTIONS" :key="item.value" :value="item.value">
              {{ $t(item.label) }}
            </option>
          </ScSelect>
          <span v-if="mediaSource" class="hint">{{ $t("sync.folders.albumUploadOnly") }}</span>
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.syncPolicy") }}</label>
          <ScSelect v-model.number="form.inc" :disabled="incDisabled">
            <option v-for="item in INC_OPTIONS" :key="item.value" :value="item.value">
              {{ $t(item.label) }}
            </option>
          </ScSelect>
          <span v-if="incDisabled" class="hint">{{ $t("sync.folders.twoWayFullOnly") }}</span>
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.deletePolicy") }}</label>
          <ScSelect v-model.number="form.dss" :disabled="form.sync === SYNC_MODE.UPLOAD">
            <option v-for="item in DSS_OPTIONS" :key="item.value" :value="item.value">
              {{ $t(item.label) }}
            </option>
          </ScSelect>
          <span class="hint">{{ $t("sync.folders.deletePolicyHint") }}</span>
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.conflictPolicy") }}</label>
          <ScSelect v-model.number="form.css" :disabled="form.sync === SYNC_MODE.UPLOAD">
            <option v-for="item in CSS_OPTIONS" :key="item.value" :value="item.value">
              {{ $t(item.label) }}
            </option>
          </ScSelect>
          <span class="hint">{{ $t("sync.folders.conflictPolicyHint") }}</span>
        </div>

        <div class="form-row">
          <label>{{ $t("sync.folders.frequency") }}</label>
          <ScInputGroup class="frequency-group">
            <ScSelect v-model.number="form.feqType" class="select freq-mode">
              <option v-for="item in FEQ_OPTIONS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </ScSelect>
            <ScInput v-model.number="form.feqQty" class="input size-input" type="number" min="1" max="366" :clearable="false"
              :disabled="form.feqType !== FREQUENCY.INTERVAL && form.feqType !== FREQUENCY.AT" />
            <ScSelect v-model.number="form.feqUnit" class="select size-unit"
              :disabled="form.feqType !== FREQUENCY.INTERVAL && form.feqType !== FREQUENCY.AT">
              <option v-for="item in FEQ_UNITS" :key="item.value" :value="item.value">
                {{ $t(item.label) }}
              </option>
            </ScSelect>
          </ScInputGroup>
        </div>

        <div class="form-row">
          <label class="checkbox">
            <input v-model="form.autoClean" type="checkbox" :disabled="!keepDaysEnabled" />
            {{ $t("sync.folders.keepEnabled") }}
          </label>
          <ScInput v-model.number="form.keepDays" class="input size-input" type="number" min="1" max="365" :clearable="false"
            :disabled="!keepDaysEnabled || !form.autoClean" :append="$t('sync.unit.day')" />
          <span class="hint">{{ $t("sync.folders.keepHint") }}</span>
        </div>
      </template>

      <template v-else-if="activeTab === 'rules'">
        <div class="form-row">
          <div class="rules-toolbar">
            <ScButton :disabled="busy" @click="rulesHelpOpen = true">
              {{ $t("sync.folders.rulesHelp.title") }}
            </ScButton>
            <ScButton :disabled="busy" @click="openAssistant">
              {{ $t("sync.folders.rulesAssistant.title") }}
            </ScButton>
            <ScButton :disabled="busy" @click="importRules">
              {{ $t("sync.folders.rulesImport") }}
            </ScButton>
          </div>
          <textarea ref="rulesTextarea" v-model="form.rules" class="input rules-textarea"
            :placeholder="$t('sync.folders.rulesPlaceholder')" @click="rememberRulesCursor"
            @keyup="rememberRulesCursor" @select="rememberRulesCursor" @blur="rememberRulesCursor"></textarea>
        </div>

        <div class="form-row">
          <label class="checkbox">
            <input v-model="form.minSizeEnabled" type="checkbox" />
            {{ $t("sync.folders.minSize") }}
          </label>
          <ScInputGroup class="size-group">
            <input v-model.number="form.minSizeValue" class="input size-input" type="number" min="0"
              :disabled="!form.minSizeEnabled" />
            <ScSelect v-model.number="form.minSizeUnit" class="select size-unit" :disabled="!form.minSizeEnabled">
              <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                {{ unit.label }}
              </option>
            </ScSelect>
          </ScInputGroup>
        </div>

        <div class="form-row">
          <label class="checkbox">
            <input v-model="form.maxSizeEnabled" type="checkbox" />
            {{ $t("sync.folders.maxSize") }}
          </label>
          <ScInputGroup class="size-group">
            <input v-model.number="form.maxSizeValue" class="input size-input" type="number" min="0"
              :disabled="!form.maxSizeEnabled" />
            <ScSelect v-model.number="form.maxSizeUnit" class="select size-unit" :disabled="!form.maxSizeEnabled">
              <option v-for="unit in SIZE_UNITS" :key="unit.value" :value="unit.value">
                {{ unit.label }}
              </option>
            </ScSelect>
          </ScInputGroup>
        </div>
      </template>
    </div>
  </div>

  <ScDialog :open="!!deleting" :title='$t("sync.folders.deleteTitle")' @close="deleting = null">
    <p class="dialog-text">
      {{ $t("sync.folders.deleteConfirm", { name: deleting.name }) }}
    </p>
    <template #actions>
      <ScButton :disabled="busy" @click="deleting = null">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="danger" :disabled="busy" @click="remove">
        {{ $t("common.action.delete") }}
      </ScButton>
    </template>
  </ScDialog>

  <ScDialog v-model:open="assistantOpen" :title='$t("sync.folders.rulesAssistant.title")' width="520px">
    <div class="assistant-form">
      <div class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.mode") }}</label>
        <ScSegmented
          v-model="assistantMode"
          :items="ASSISTANT_MODES"
          :aria-label="$t('sync.folders.rulesAssistant.mode')"
        />
      </div>
      <div class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.target") }}</label>
        <ScSegmented
          v-model="assistantTarget"
          :items="ASSISTANT_TARGETS"
          :aria-label="$t('sync.folders.rulesAssistant.target')"
        />
      </div>

      <div v-if="assistantTarget === 'kind'" class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.kinds") }}</label>
        <div class="checks">
          <label v-for="cat in ASSISTANT_CATS" :key="cat.value" class="checkbox">
            <input
              type="checkbox"
              :checked="assistantKinds.includes(cat.value)"
              @change="toggleAssistantKind(cat.value)"
            />
            {{ $t(cat.label) }}
          </label>
        </div>
      </div>
      <div v-else-if="assistantTarget === 'ext'" class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.exts") }}</label>
        <input v-model="assistantExts" class="input" :placeholder="$t('sync.folders.rulesAssistant.extsPlaceholder')" />
      </div>
      <div v-else-if="assistantTarget === 'dir'" class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.dirs") }}</label>
        <input v-model="assistantDirs" class="input" :placeholder="$t('sync.folders.rulesAssistant.dirsPlaceholder')" />
      </div>
      <div v-else class="form-row">
        <label>{{ $t("sync.folders.rulesAssistant.names") }}</label>
        <input v-model="assistantNames" class="input" :placeholder="$t('sync.folders.rulesAssistant.namesPlaceholder')" />
      </div>

      <span v-if="assistantError" class="hint hint-error">{{ assistantError }}</span>
      <span class="hint">{{ $t("sync.folders.rulesAssistant.hint") }}</span>
    </div>
    <template #actions>
      <ScButton @click="assistantOpen = false">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="busy" @click="generateRules">
        {{ $t("sync.folders.rulesAssistant.generate") }}
      </ScButton>
    </template>
  </ScDialog>

  <ScDialog v-model:open="rulesHelpOpen" :title='$t("sync.folders.rulesHelp.title")' width="640px">
    <div class="rules-help">
      <p class="rules-help__intro">{{ $t("sync.folders.rulesHelp.intro") }}</p>

      <h4>{{ $t("sync.folders.rulesHelp.syntaxTitle") }}</h4>
      <ul>
        <li v-for="key in RULES_HELP_SYNTAX" :key="key">{{ $t(key) }}</li>
      </ul>

      <h4>{{ $t("sync.folders.rulesHelp.priorityTitle") }}</h4>
      <p>{{ $t("sync.folders.rulesHelp.priority") }}</p>

      <h4>{{ $t("sync.folders.rulesHelp.examplesTitle") }}</h4>
      <div v-for="item in RULES_HELP_EXAMPLES" :key="item.codeKey" class="rules-help__example">
        <p>{{ $t(item.labelKey) }}</p>
        <pre>{{ $t(item.codeKey) }}</pre>
      </div>

      <h4>{{ $t("sync.folders.rulesHelp.noticeTitle") }}</h4>
      <ul>
        <li v-for="key in RULES_HELP_NOTICES" :key="key">{{ $t(key) }}</li>
      </ul>

      <p class="hint">{{ $t("sync.folders.rulesHelp.footer") }}</p>
    </div>
    <template #actions>
      <ScButton type="primary" @click="rulesHelpOpen = false">
        {{ $t("common.action.close") }}
      </ScButton>
    </template>
  </ScDialog>

  <ScDialog :open="pickerOpen" :title='$t("sync.folders.pickLocalTitle")' :close-on-mask="false" width="520px"
    @close="pickerOpen = false">
    <!-- 存储卷切换：桌面端为磁盘盘符，移动端为内部存储 / 外置卡，当前卷高亮 -->
    <div class="picker-toolbar">
      <div class="drive-list">
        <button v-for="root in roots" :key="root" type="button" class="chip" :class="{ active: isPickerRoot(root) }"
          @click="openDir(root)">
          {{ rootLabel(root) }}
        </button>
      </div>
    </div>

    <div class="picker-pathbar">
      <p class="path" :title="pickerPath">{{ pickerPath || "—" }}</p>
      <button type="button" class="chip picker-up" :disabled="!canGoUp" @click="goUp">
        {{ $t("common.action.up") }}
      </button>
    </div>
    <div class="picker-list">
      <p v-if="pickerLoading" class="picker-empty">{{ $t("common.state.loading") }}</p>
      <p v-else-if="pickerDirs.length === 0" class="picker-empty">
        {{ $t("sync.folders.noSubdirs") }}
      </p>
      <button v-for="entry in pickerDirs" :key="entry.path" type="button" class="picker-item"
        @dblclick="enterDir(entry)" @click="enterDir(entry)">
        <span class="file-mark dir">D</span>
        <span class="file-name">{{ entry.name }}</span>
      </button>
    </div>
    <template #actions>
      <ScButton @click="pickerOpen = false">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="!pickerPath" @click="chooseDir">
        {{ $t("sync.folders.chooseThis") }}
      </ScButton>
    </template>
  </ScDialog>

  <ScDialog :open="remoteOpen" :title='$t("sync.folders.pickRemoteTitle")' :close-on-mask="false" width="520px"
    @close="remoteOpen = false">

    <ScBreadcrumb :items="remoteCrumbItems" :max-items="0" @select="goRemote" />

    <p class="path" :title="remoteCurrentPath">{{ remoteCurrentPath || "/" }}</p>
    <div class="picker-list">
      <p v-if="remoteLoading" class="picker-empty">{{ $t("common.state.loading") }}</p>
      <p v-else-if="remoteItems.length === 0" class="picker-empty">
        {{ $t("sync.folders.noSubdirs") }}
      </p>
      <button v-for="entry in remoteItems" :key="entry.id" type="button" class="picker-item"
        :class="{ active: remoteSelected?.id === entry.id }" @click="selectRemote(entry)"
        @dblclick="enterRemote(entry)">
        <span class="file-mark dir">D</span>
        <span class="file-name">{{ entry.name }}</span>
      </button>
    </div>
    <template #actions>
      <ScButton @click="remoteOpen = false">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="!remoteSelected && !remoteCurrentPath" @click="chooseRemotePath">
        {{ $t("sync.folders.chooseThis") }}
      </ScButton>
    </template>
  </ScDialog>
</template>

<style scoped>
.dialog-body {
  flex: 1;
  padding: 12px 2px;
}

.form-row {
  margin-bottom: 12px;
}

/* 本地 / 远端路径组与上方名称输入框等宽：组占满整行，输入框吃掉按钮之外的剩余宽度
   （ScInputGroup 默认 inline-flex 按内容宽度收缩）。 */
.path-group {
  width: 100%;
}

.path-group>.sc-input {
  flex: 1;
  min-width: 0;
}

.hint {
  font-size: 12px;
  color: var(--muted);
}

.rules-toolbar {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-bottom: 8px;
}

.rules-help {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.rules-help h4 {
  margin: 8px 0 0;
  font-size: var(--sc-font-md);
}
.rules-help p,
.rules-help li {
  margin: 0;
  line-height: 1.6;
}
.rules-help ul {
  margin: 0;
  padding-left: 20px;
}
.rules-help__example pre {
  margin: 0;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel-alt);
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  line-height: 1.5;
  white-space: pre-wrap;
}

.assistant-form {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.assistant-form .form-row {
  margin-bottom: 0;
}

.hint-error {
  color: var(--sc-error);
}

.size-group,
.frequency-group {
  max-width: 100%;
}

.rules-textarea {
  width: 100%;
  min-height: 220px;
  resize: vertical;
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  line-height: 1.5;
}

.album-row {
  margin-top: 8px;
}

.sync-editor {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}

.freq-mode {
  width: 100px;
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

/* 弹层骨架统一由 ScDialog 提供（遮罩 100），子弹层按 DOM 顺序叠在主编辑器之上。 */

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
  padding: 10px 14px;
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
  .picker-list {
    height: 44vh;
  }
}
</style>
