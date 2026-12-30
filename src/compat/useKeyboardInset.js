// @compat[android-ime] 移动端软键盘适配（B 类：Android 平台适配，集中归档于 src/compat/）
// 背景：Android WebView 直到 M139 才支持「IME 调整视觉视口大小」，WebView 83 下
// visualViewport 固定，必须靠宿主 adjustResize 收缩 WebView 才能感知键盘高度。
// 移除条件：最低 WebView >= 139 且各编辑器无需手动跟随光标时。
// 全局单例行为：
// - adjustResize 生效（布局视口收缩）：--keyboard-height 保持 0，避免二次压缩，
//   仅置 keyboardOpen=true 供便签隐藏排版工具栏；
// - 老 ROM 上 adjustResize 未生效：按 visualViewport 差值或原生 --ime-height 兜底
//   输出 --keyboard-height，供 ScFullscreenDialog 抬高底边；
// - 键盘态变化与输入时自动把 textarea / contenteditable 的光标滚入可见区。
import { ref } from "vue";

const MIN_KEYBOARD = 120;
const CARET_MARGIN = 24;

let keyboardHeight = 0;
export const keyboardOpen = ref(false);

let installed = false;
let layoutHeight = 0;
let lastOpen = false;
let blurTimer = null;
let caretRaf = 0;

/** 合并同一帧内的光标跟随请求，避免连续输入频繁触发同步布局测量。 */
function scheduleCaretCheck() {
  if (caretRaf) return;
  caretRaf = requestAnimationFrame(() => {
    caretRaf = 0;
    if (keyboardOpen.value) ensureCaretVisible();
  });
}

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
  if (!editing || keyboardHeight === 0) {
    layoutHeight = Math.max(layoutHeight, window.innerHeight, vv.height);
  }
  if (layoutHeight === 0) {
    return;
  }

  // 原生 applyInsets() 写入的实测 IME 高度（CSS px）：用于判定键盘态，宿主未收缩时作抬底兜底
  const nativeIme =
    parseFloat(document.documentElement.style.getPropertyValue("--ime-height")) || 0;
  const layoutShrunk = layoutHeight - window.innerHeight >= MIN_KEYBOARD;
  let overlap = 0;
  if (editing && !layoutShrunk) {
    const visualBottom = vv.height + Math.max(0, vv.offsetTop);
    overlap = Math.max(0, layoutHeight - visualBottom);
    if (overlap < MIN_KEYBOARD) {
      overlap = nativeIme >= MIN_KEYBOARD ? nativeIme : 0;
    }
  }

  const nextHeight = Math.round(overlap);
  const nextOpen = editing && (nextHeight >= MIN_KEYBOARD || layoutShrunk);
  const heightChanged = Math.abs(nextHeight - keyboardHeight) > 8;
  keyboardHeight = nextHeight;
  keyboardOpen.value = nextOpen;
  document.documentElement.style.setProperty(
    "--keyboard-height",
    `${nextHeight}px`,
  );

  if (heightChanged || nextOpen !== lastOpen) {
    lastOpen = nextOpen;
    scheduleCaretCheck();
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
  // 键盘打开期间连续输入也跟随光标，统一收口，避免每个编辑页重复绑定 input
  window.addEventListener("input", scheduleCaretCheck, true);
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
    keyboardHeight = 0;
    keyboardOpen.value = false;
    document.documentElement.style.setProperty("--keyboard-height", "0px");
    sync();
  });
  sync();
}
