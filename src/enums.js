// 业务枚举，数值与旧客户端数据库及后端 model 常量保持一致。

export const SYNC_MODE = { UPLOAD: 1, DOWNLOAD: 2, BOTH: 3 };

export const WATCH = { IDLE: 0, RUNNING: 1, PAUSED: 2, STOPPED: 3 };

// 手动任务（立即扫描 / 立即同步）的执行状态
export const MANUAL = { NONE: 0, SCAN: 1, RUN: 2 };

export const REMOTE_NODE = { DEVICE: 4, SECRET: 6, PUBLIC: 7 };

// 远端空间根目录编号（dir_id = 0 时服务端自动定位对应空间根）。
export const ROOT_DIR_ID = "0";

// 私密口令长度范围（与服务端 NasResUploadConst 保持一致）。
export const PASSCODE_MIN_LENGTH = 4;
export const PASSCODE_MAX_LENGTH = 32;

export const BOOLEAN = { NO: 1, YES: 2 };

export const CONFLICT = {
  TIME_FIRST: 1,
  LOCAL_FIRST: 2,
  REMOTE_FIRST: 3,
  SMART: 4,
};

export const DELETE_STRATEGY = { SKIP: 1, LOGICAL: 2, PHYSICAL: 3 };

export const FREQUENCY = { REALTIME: 1, INTERVAL: 2, AT: 3, MANUAL: 5 };

export const FREQUENCY_UNIT = {
  SECOND: 1,
  MINUTE: 2,
  HOUR: 3,
  DAY: 4,
  WEEK: 5,
  MONTH: 6,
  QUARTER: 7,
  YEAR: 8,
};

export const FILE_KIND = {
  NONE: 0,
  DIR: 10,
  BYTE: 20,
  TEXT: 30,
  LOGS: 31,
  CODE: 32,
  IMAGE: 41,
  AUDIO: 42,
  VIDEO: 43,
  OFFICE: 50,
  ARCHIVE: 60,
  // 规则助手专用分类，不对应服务端 kind。
  TEMP: 90,
  BACKUP: 91,
};

export const FILE_TYPE = { DIR: 10, DOC: 20 };

export const DIRECTION = { UPLOAD: 1, DOWNLOAD: 2 };

export const HANDLE = { PENDING: 1, PAUSED: 2, RUNNING: 3, DONE: 4 };

export const RESULT = { NONE: 0, FAILURE: 1, SUCCESS: 2 };

export const OPT = {
  NONE: 0,
  DELETE: 1,
  RESTORE: 2,
  CREATE: 11,
  CHANGE: 12,
  RENAME: 13,
  MOVE: 14,
  COPY: 15,
  COMPRESS: 21,
  EXTRACT: 22,
  SHARE: 23,
  UNSHARE: 24,
  PRIVATE: 25,
  UNPRIVATE: 26,
};

export const GTD_HANDLE = { TODO: 1, DOING: 2, DONE: 3 };

export const GTD_CRITICALITY = { LEVEL_1: 1, LEVEL_2: 2, LEVEL_3: 3, LEVEL_4: 4 };

// 紧要性色阶（CSS 语义令牌，集中定义避免双端各写一份硬编码；tokens.css 提供实际色值）
export const GTD_CRITICALITY_COLOR = {
  [GTD_CRITICALITY.LEVEL_1]: "var(--sc-criticality-1)",
  [GTD_CRITICALITY.LEVEL_2]: "var(--sc-criticality-2)",
  [GTD_CRITICALITY.LEVEL_3]: "var(--sc-criticality-3)",
  [GTD_CRITICALITY.LEVEL_4]: "var(--sc-criticality-4)",
};

export const GTD_PRIORITY = { LOW: 1, MEDIUM: 2, HIGH: 3 };

export const GTD_REMIND = { CLOSE: 1, OPEN: 2 };

export const GTD_NOTICE = { NONE: 0, SMS: 1, EMAIL: 2, ALERT: 3 };

// 便签内容类型，与 nas_app_notes.types 一致
export const NOTE_TYPE = { TEXT: 1, HTML: 2, MARKDOWN: 3 };

export const PAGE = { SIZE: 50, REMOTE_LIMIT: 200, DIR_TREE: 500, TASK_POLL_MS: 5000 };

// 服务端 NasApiState / Rust state 与客户端共用的业务状态键（单一来源）
export const API_STATE = Object.freeze({
  SECRET_LOCKED: "api.state.secret.locked",
  UPLOAD_CANCELED: "api.state.common.upload.canceled",
  UPLOAD_TOO_LARGE: "api.state.common.upload.too_large",
  INVALID_NAME: "api.state.common.invalid_name",
  DUPLICATE: "api.state.common.duplicate",
});

// 上传弹层阶段（ScUpload 与 useUploadQueue 共用，避免两处重复定义）
export const UPLOAD_PHASE = Object.freeze({
  CONFIRM: "confirm",
  RUNNING: "running",
  DONE: "done",
});

// 桌面单行工具条动作键与常驻项；非主操作收进「更多」菜单，文案走 labelKey 状态化渲染。
export const TOOLBAR_ACTION = Object.freeze({
  UP: "up",
  CREATE_FOLDER: "createFolder",
  UPLOAD: "upload",
  MOVE_IN_SECRET: "moveInSecret",
  MOVE_WITHIN_SECRET: "moveWithinSecret",
  MOVE: "move",
  ADD_TAG: "addTag",
  RENAME: "rename",
  DELETE: "delete",
  RETRY: "retry",
  CLEAR: "clear",
});

export const REMOTE_TOOLBAR_PRIMARY_KEYS = Object.freeze([
  TOOLBAR_ACTION.UP,
  TOOLBAR_ACTION.CREATE_FOLDER,
  TOOLBAR_ACTION.UPLOAD,
]);
