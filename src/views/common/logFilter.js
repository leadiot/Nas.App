import { reactive } from "vue";

// 同步目录页跳转到日志页时携带的目录筛选条件。
// 桌面与移动端日志视图共用，故放在跨端的 common 目录。
export const logFilter = reactive({
  folderId: "",
  token: 0,
});

export function filterLogsByFolder(folder) {
  logFilter.folderId = String(folder.id);
  logFilter.token += 1;
}
