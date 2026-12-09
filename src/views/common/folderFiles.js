import { reactive } from "vue";

// 同步目录页点击整行进入「同步文件」时携带的目录信息。
// FoldersView（桌面/移动共用）负责写入，移动端 SyncView 负责读取；
// 与 logFilter 一样放在跨端 common 目录，避免移动端反向依赖 desktop 目录。
// token 用于 KeepAlive 缓存下区分「切换了另一个目录」与「切回同一目录」。
export const activeFolder = reactive({
  id: "",
  // 同步目录根层固定从 1 开始，层级下钻时由同步文件页按台账记录 id 覆盖。
  dirId: "1",
  name: "",
  localPath: "",
  token: 0,
});

export function openFolderFiles(folder, dirId = "1") {
  activeFolder.id = String(folder?.id ?? "");
  activeFolder.dirId = String(dirId ?? "1");
  activeFolder.name = folder?.name ?? "";
  activeFolder.localPath = folder?.localPath ?? "";
  activeFolder.token += 1;
}
