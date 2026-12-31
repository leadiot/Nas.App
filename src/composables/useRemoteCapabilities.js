// 远端空间能力表：移动端 RemoteSpaceView 作为通用列表壳，按能力装配操作而非按空间复制视图。
// 与服务端 Nas.Server/Res/File/NasResSpacePolicy 的「空间 × 层级 × 操作」静态矩阵同源；
// rootCreate / rootUpload 指根层级下可创建 / 上传子项，空间根节点本身不可删改（服务端硬校验）。
export const REMOTE_SPACES = {
  DEVICES: "devices",
  PUBLIC: "public",
  SECRET: "secret",
  TRASH: "trash",
};

export { ROOT_DIR_ID } from "@/enums";

// 空间存储根路径，与服务端 NasEnv.PathPublic / PathDevices / PathSecret 及 Rust Space::root_path 对齐。
export const REMOTE_ROOT_PATH = Object.freeze({
  [REMOTE_SPACES.PUBLIC]: "/Public",
  [REMOTE_SPACES.DEVICES]: "/Devices",
  [REMOTE_SPACES.SECRET]: "/Secret",
});

// 目标目录选择器空间范围：通用「移动到」仅列公共 / 设备（进入私密由独立的「移入私密」操作）；
// 「移入私密」仅列私密目录。
export const MOVE_TARGET_SPACES = Object.freeze([
  REMOTE_SPACES.PUBLIC,
  REMOTE_SPACES.DEVICES,
]);
export const SECRET_TARGET_SPACES = Object.freeze([REMOTE_SPACES.SECRET]);

// 路径层级谓词，与服务端 NasEnv.IsDevicesRoot / IsRemoteSpaceRoot 及 Rust is_devices_root_layer 对齐。
// 层级由 path 派生，不持久化第二份事实；用于目标树可选性判定。
export function isSpaceRootPath(path) {
  const trimmed = String(path || "").replace(/\/+$/, "");
  return Object.values(REMOTE_ROOT_PATH).includes(trimmed);
}

export function isDevicesRootLayer(path) {
  const trimmed = String(path || "").replace(/\/+$/, "");
  const devicesRoot = REMOTE_ROOT_PATH[REMOTE_SPACES.DEVICES];
  if (trimmed === devicesRoot) return true;
  const prefix = `${devicesRoot}/`;
  return trimmed.startsWith(prefix) && !trimmed.slice(prefix.length).includes("/");
}

/** 路径相对空间根的层级：根为 1、直接子级为 2，依此类推；非本空间路径返回 0。 */
export function pathDepth(space, path) {
  const root = REMOTE_ROOT_PATH[space];
  if (!root) return 0;
  const trimmed = String(path || "").replace(/\/+$/, "");
  if (trimmed === root) return 1;
  if (!trimmed.startsWith(`${root}/`)) return 0;
  return trimmed.slice(root.length).split("/").filter(Boolean).length + 1;
}

// 层级只读目录：目录自身不可删改 / 移出，也不能作为新建 / 上传 / 移入的父目录；
// 同层文件不受限。与服务端 NasResSpacePolicy 的 devices_second / space_second 规则同源。
export function isDirWriteBlocked(space, depth) {
  if (space === REMOTE_SPACES.DEVICES) return depth === 3;
  if (space === REMOTE_SPACES.PUBLIC || space === REMOTE_SPACES.SECRET) return depth === 2;
  return false;
}

export const NO_CAPABILITIES = Object.freeze({
  rootCreate: false,
  rootUpload: false,
  upload: false,
  rename: false,
  delete: false,
  move: false,
  moveInSecret: false,
  share: false,
  ticket: false,
});

// 设备 / 公共共享的操作能力；根层级写权限由各空间单独声明。
const NON_SECRET_CAPABILITIES = Object.freeze({
  ...NO_CAPABILITIES,
  upload: true,
  rename: true,
  delete: true,
  move: true,
  moveInSecret: true,
  share: true,
});

export const REMOTE_CAPABILITIES = Object.freeze({
  // 设备一级目录（设备空间根层级）只读：禁创建 / 删除 / 改名 / 上传，进入子目录后可操作
  [REMOTE_SPACES.DEVICES]: Object.freeze({
    ...NON_SECRET_CAPABILITIES,
  }),
  // 公共根层级允许创建 / 上传 / 删改子项（根节点本身不可删改）
  [REMOTE_SPACES.PUBLIC]: Object.freeze({
    ...NON_SECRET_CAPABILITIES,
    rootCreate: true,
    rootUpload: true,
  }),
  // 私密根层级允许创建 / 上传 / 删改子项（根节点本身不可删改）
  [REMOTE_SPACES.SECRET]: Object.freeze({
    ...NO_CAPABILITIES,
    rootCreate: true,
    rootUpload: true,
    upload: true,
    rename: true,
    delete: true,
    move: true,
    ticket: true,
  }),
});

export function remoteCapabilities(space) {
  return REMOTE_CAPABILITIES[space] || NO_CAPABILITIES;
}
