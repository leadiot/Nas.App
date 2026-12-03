// 状态栏信息区：桌面端由 DesktopLayout 展示，业务组件调用 setStatusMessage 写入。
// 消息为空时展示默认文案（系统准备就绪），传入空字符串即可恢复默认。
import { reactive } from "vue";

export const statusBar = reactive({ message: "" });

export function setStatusMessage(message) {
  statusBar.message = String(message ?? "");
}

export function clearStatusMessage() {
  statusBar.message = "";
}
