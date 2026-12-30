// @compat[adjustPan] 移动端软键盘适配（B 类：Android adjustPan 平台适配，集中归档于 src/compat/）
// 移除条件：宿主改为 adjustResize 且各编辑器无需手动跟随光标时。
// 移动端软键盘适配（全局单例）：
// - Android 使用 adjustPan（避免老系统/ROM 上 adjustResize 收缩布局视口造成下半屏空白），
//   布局视口不随键盘收缩，按 visualViewport 差值输出 --keyboard-height，
//   供 ScFullscreenDialog 抬高底边；若宿主已启用 adjustResize 使布局视口收缩，则保持 0
//   避免二次压缩；
// - 键盘态变化时自动把 textarea / contenteditable 的光标滚入可见区。
import { ref } from "vue";

const MIN_KEYBOARD = 120;
const CARET_MARGIN = 24;

export const keyboardHeight = ref(0);
export const keyboardOpen = ref(false);

let installed = false;
let layoutHeight = 0;
let lastOpen = false;
let blurTimer = null;

function isEditing() {
  const el = document.activeElement;
  return Boolean(
    el &&
      (el.tagName === "TEXTAREA" ||
        el.tagName === "INPUT" ||
        el.isContentEditable),
  );
}

/** 用镜像元素近似测量 textarea 中光标相对滚动内容的纵向位置（含自动换行）。 */
function measureTextareaCaretTop(el) {
  const style = getComputedStyle(el);
  const mirror = document.createElement("div");
  const copied = [
    "fontFamily",
    "fontSize",
    "fontWeight",
    "fontStyle",
    "lineHeight",
    "letterSpacing",
    "paddingTop",
    "paddingRight",
    "paddingBottom",
    "paddingLeft",
    "borderTopWidth",
    "borderRightWidth",
    "borderBottomWidth",
    "borderLeftWidth",
    "boxSizing",
    "tabSize",
    "textIndent",
    "textTransform",
  ];
  for (const key of copied) {
    mirror.style[key] = style[key];
  }
  mirror.style.position = "absolute";
  mirror.style.top = "0";
  mirror.style.left = "-9999px";
  mirror.style.visibility = "hidden";
  mirror.style.whiteSpace = "pre-wrap";
  mirror.style.overflowWrap = "break-word";
  mirror.style.width = `${el.offsetWidth}px`;
  mirror.style.height = "auto";

  mirror.appendChild(
    document.createTextNode(el.value.slice(0, el.selectionStart ?? 0)),
  );
  const marker = document.createElement("span");
  marker.textContent = "\u200b";
  mirror.appendChild(marker);
  document.body.appendChild(mirror);
  try {
    return marker.offsetTop;
  } finally {
    // 读取 offsetTop 会触发同步布局；无论是否异常都移除镜像，避免残留 DOM 节点
    mirror.remove();
  }
}

/** 把当前焦点处的光标滚入编辑区可见范围；非 textarea / contenteditable 直接跳过。 */
export function ensureCaretVisible(el = document.activeElement) {
  if (!el || document.activeElement !== el) {
    return;
  }

  if (el.tagName === "TEXTAREA") {
    const style = getComputedStyle(el);
    const lineHeight = parseFloat(style.lineHeight) || 20;
    const caretTop = measureTextareaCaretTop(el);
    const viewTop = el.scrollTop;
    const viewBottom = viewTop + el.clientHeight;

    if (caretTop < viewTop + CARET_MARGIN) {
      el.scrollTop = Math.max(0, caretTop - CARET_MARGIN);
    } else if (caretTop + lineHeight > viewBottom - CARET_MARGIN) {
      el.scrollTop = caretTop - el.clientHeight + lineHeight + CARET_MARGIN;
    }
    return;
  }

  if (!el.isContentEditable) {
    return;
  }

  const selection = window.getSelection();
  const range = selection?.rangeCount ? selection.getRangeAt(0) : null;
  if (!range || !el.contains(range.startContainer)) {
    return;
  }

  const rects = range.getClientRects();
  const rect = rects.length
    ? rects[rects.length - 1]
    : range.startContainer.parentElement?.getBoundingClientRect?.();
  if (!rect || !rect.height) {
    return;
  }

  const box = el.getBoundingClientRect();
  const visibleBottom = Math.min(
    box.bottom,
    window.visualViewport?.height ?? window.innerHeight,
  );
  if (rect.bottom > visibleBottom - CARET_MARGIN) {
    el.scrollTop += rect.bottom - visibleBottom + CARET_MARGIN;
  } else if (rect.top < box.top + CARET_MARGIN) {
    el.scrollTop -= box.top + CARET_MARGIN - rect.top;
  }
}

function sync() {
  const vv = window.visualViewport;
  if (!vv) {
    return;
  }

  const editing = isEditing();
  // 基线只记录无键盘（或尚未检测到键盘遮挡）时的完整视口高度
  if (!editing || keyboardHeight.value === 0) {
    layoutHeight = Math.max(layoutHeight, window.innerHeight, vv.height);
  }
  if (layoutHeight === 0) {
    return;
  }

  const layoutShrunk = layoutHeight - window.innerHeight >= MIN_KEYBOARD;
  let overlap = 0;
  if (editing && !layoutShrunk) {
    const visualBottom = vv.height + Math.max(0, vv.offsetTop);
    overlap = Math.max(0, layoutHeight - visualBottom);
    if (overlap < MIN_KEYBOARD) {
      overlap = 0;
    }
  }

  const nextHeight = Math.round(overlap);
  const nextOpen =
    editing && (nextHeight >= MIN_KEYBOARD || layoutShrunk);
  const heightChanged = Math.abs(nextHeight - keyboardHeight.value) > 8;
  keyboardHeight.value = nextHeight;
  keyboardOpen.value = nextOpen;
  document.documentElement.style.setProperty(
    "--keyboard-height",
    `${nextHeight}px`,
  );

  if (heightChanged || nextOpen !== lastOpen) {
    lastOpen = nextOpen;
    requestAnimationFrame(() => ensureCaretVisible());
  }
}

/** 在应用入口安装一次；桌面端无 visualViewport 键盘行为时保持变量为 0。 */
export function installKeyboardInset() {
  if (installed || typeof window === "undefined" || !window.visualViewport) {
    return;
  }
  installed = true;
  layoutHeight = window.innerHeight;

  const vv = window.visualViewport;
  vv.addEventListener("resize", sync);
  vv.addEventListener("scroll", sync);
  window.addEventListener("resize", sync);
  window.addEventListener("focusin", sync);
  window.addEventListener("focusout", () => {
    clearTimeout(blurTimer);
    blurTimer = setTimeout(() => {
      if (!isEditing()) {
        sync();
      }
    }, 120);
  });
  window.addEventListener("orientationchange", () => {
    layoutHeight = 0;
    keyboardHeight.value = 0;
    keyboardOpen.value = false;
    document.documentElement.style.setProperty("--keyboard-height", "0px");
    sync();
  });
  sync();
}
