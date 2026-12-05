/** 同一时刻只允许一个左滑菜单展开。 */
export const swipeState = { close: null };

/** 关闭当前展开的左滑行；导航、弹窗等切换场景在列表层调用。 */
export function closeOpenSwipe() {
  swipeState.close?.();
}
