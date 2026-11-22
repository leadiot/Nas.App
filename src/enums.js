// 业务枚举，数值与旧客户端数据库及后端 model 常量保持一致。

export const SYNC_MODE = { UPLOAD: 1, DOWNLOAD: 2, BOTH: 3 };

export const WATCH = { IDLE: 0, RUNNING: 1, PAUSED: 2, STOPPED: 3 };

export const REMOTE_NODE = { DEVICE: 4, SECRET: 6, PUBLIC: 7 };

export const BOOLEAN = { NO: 1, YES: 2 };

export const CONFLICT = {
  TIME_FIRST: 1,
  LOCAL_FIRST: 2,
  REMOTE_FIRST: 3,
  KEEP_BOTH: 4,
};

export const DELETE_STRATEGY = { SKIP: 1, LOGICAL: 2, PHYSICAL: 3 };

export const FREQUENCY = { REALTIME: 1, INTERVAL: 2, AT: 3, MANUAL: 5 };

export const FREQUENCY_UNIT = { SECOND: 1, MINUTE: 2, HOUR: 3, DAY: 4 };

export const FILE_KIND = {
  NONE: 0,
  IMAGE: 41,
  AUDIO: 42,
  VIDEO: 43,
  OFFICE: 50,
  ARCHIVE: 60,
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

export const GTD_STATUS = { TODO: 0, DOING: 1, DONE: 2, CANCELED: 3 };

export const GTD_PRIORITY = { LOW: 0, MEDIUM: 1, HIGH: 2, URGENT: 3 };

export const PAGE = { SIZE: 50, REMOTE_LIMIT: 200, TASK_POLL_MS: 5000 };
