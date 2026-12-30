// 远端空间能力表：移动端 RemoteSpaceView 作为通用列表壳，按能力装配操作而非按空间复制视图。
export const REMOTE_CAPABILITIES = {
  devices: {
    rootCreate: false,
    upload: true,
    move: true,
    moveInSecret: true,
    share: true,
    ticket: false,
  },
  public: {
    rootCreate: false,
    upload: true,
    move: true,
    moveInSecret: true,
    share: true,
    ticket: false,
  },
  secret: {
    rootCreate: true,
    upload: true,
    move: true,
    moveInSecret: false,
    share: false,
    ticket: true,
  },
};

export function remoteCapabilities(space) {
  return REMOTE_CAPABILITIES[space] || {
    rootCreate: false,
    upload: false,
    move: false,
    moveInSecret: false,
    share: false,
    ticket: false,
  };
}
