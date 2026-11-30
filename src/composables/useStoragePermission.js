import { storagePermissionCheck, storagePermissionRequest } from "@/api";
import { t } from "@/i18n";
import { showToast } from "@/composables/useToast";

/**
 * 执行文件访问权限门控：已授权返回 true；未授权时提示并打开系统设置，返回 false，
 * 由用户授予后再次点击操作继续（Android 设置页没有回调，不阻塞本次调用）。
 *
 * 桌面端 / 浏览器预览没有 Android 权限概念，check 恒为真或 invoke 直接拒绝，
 * 两种情况都视为已授权，保证原有流程不受影响。
 */
export async function ensureStoragePermission() {
  try {
    const { granted } = await storagePermissionCheck();
    if (granted) return true;
  } catch {
    return true;
  }
  showToast(t("sync.folders.storageRequired"));
  try {
    await storagePermissionRequest();
  } catch {
    // 引导失败也由上述 toast 提示，不抛出打断调用方
  }
  return false;
}
