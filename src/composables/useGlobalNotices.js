import { computed, reactive } from "vue";
import { session } from "@/session";

/**
 * 全局持续状态通知（与 ScToast 的瞬时浮层分工）：
 *   - ScNoticeBar：常驻、参与布局、在 appbar 正下方，页面无需感知；
 *   - ScToast：短暂消息、fixed 浮层、不占布局。
 *
 * session.offline 派生一条常驻通知；其余业务态（网络恢复、同步暂停、
 * 版本更新等）用 pushNotice / dismissNotice 管理，宿主只渲染一份。
 */
const custom = reactive([]);
let seq = 0;

export function pushNotice(notice) {
  const id = notice.id || `notice-${++seq}`;
  const item = { level: "warning", ...notice, id };
  const index = custom.findIndex((entry) => entry.id === id);
  if (index >= 0) custom.splice(index, 1, item);
  else custom.push(item);
  return id;
}

export function dismissNotice(id) {
  const index = custom.findIndex((entry) => entry.id === id);
  if (index >= 0) custom.splice(index, 1);
}

export const globalNotices = computed(() => [
  ...(session.offline
    ? [{ id: "offline", level: "warning", messageKey: "layout.state.offlineModeHint" }]
    : []),
  ...custom,
]);
