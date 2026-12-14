// 左滑行共享状态：模块级单例 + 工具函数（对齐 composables/useToast 的模式）。
/** 同一时刻只允许一个左滑菜单展开。 */
export const swipeState = { close: null };

/** 关闭当前展开的左滑行；导航、弹窗等切换场景在列表层调用。 */
export function closeOpenSwipe() {
  swipeState.close?.();
}
