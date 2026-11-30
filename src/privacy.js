import { appExit, getSetting, setSetting } from "@/api";

const KEY = "privacy.agreed";

/** 是否已同意隐私政策。 */
export async function isAgreed() {
  try {
    const value = await getSetting(KEY);
    return String(value ?? "").toLowerCase() === "true";
  } catch {
    return false;
  }
}

/** 写入已同意标记，同意后才继续启动主流程。 */
export async function markAgreed() {
  await setSetting(KEY, "true");
}

/** 强制退出 App。
 *  - Tauri 桌面端：走 Rust 端 app.exit(0) 结束进程。
 *  - Tauri 移动端：走 Rust 端 app.exit(0) 结束当前 Activity 栈。
 *  - 浏览器预览：退化为 window.close()。
 */
export async function quitApp() {
  try {
    await appExit();
  } catch {
    try { window.close(); } catch {}
  }
}
