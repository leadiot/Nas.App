// 远端空间能力表：移动端 RemoteSpaceView 作为通用列表壳，按能力装配操作而非按空间复制视图。
// 与服务端 Nas.Server/Res/File/NasResSpacePolicy 的「空间 × 层级 × 操作」静态矩阵同源；
// 三空间写能力一致，可写到哪一层统一由层级谓词 isWriteParentBlocked / isEntryModifyBlocked 决定
// （私密空间无同步根，根层级与根下条目均放开）。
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

// 目标目录选择器空间范围：非私密「移动到」/ 私密「移出私密」仅列公共 / 设备；
// 「移入私密」与私密「移动到」仅列私密目录。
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

// 层级只读（与服务端 NasResSpacePolicy 同源）：
// 1) isWriteParentBlocked：该层目录不能作为父目录写入（上传 / 新建 / 移入）——设备根与设备节点、公共根；私密根无同步根约束可写；
// 2) isEntryModifyBlocked：该层目录自身不可删除 / 改名 / 移出——设备根 / 设备节点 / 同步根、公共根 / 公共同步根；私密空间无同步根，全部放开。
// 同步根内部（更深层级）回归完全可写，同层文件也不受删改限制（规则表 DirectoryOnly）。
export function isWriteParentBlocked(space, depth) {
  if (space === REMOTE_SPACES.DEVICES) return depth >= 1 && depth <= 2;
  if (space === REMOTE_SPACES.PUBLIC) return depth === 1;
  return false;
}

export function isEntryModifyBlocked(space, depth) {
  if (space === REMOTE_SPACES.DEVICES) return depth >= 1 && depth <= 3;
  if (space === REMOTE_SPACES.PUBLIC) {
    return depth >= 1 && depth <= 2;
  }
  return false;
}

export const NO_CAPABILITIES = Object.freeze({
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
  // 设备：根与设备节点不可写，同步根自身不可删改但可写入（层级判定见 isWriteParentBlocked / isEntryModifyBlocked）
  [REMOTE_SPACES.DEVICES]: Object.freeze({
    ...NON_SECRET_CAPABILITIES,
  }),
  // 公共：根与同步根两层只读，同步根内部可写
  [REMOTE_SPACES.PUBLIC]: Object.freeze({
    ...NON_SECRET_CAPABILITIES,
  }),
  // 私密：无同步根约束，根可写、根下目录与文件可删改，另加票据能力
  [REMOTE_SPACES.SECRET]: Object.freeze({
    ...NO_CAPABILITIES,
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
