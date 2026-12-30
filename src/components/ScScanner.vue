<!--
 * ScScanner —— 移动端相机扫码取景层（平台专属）。
 * 职责边界：只负责「扫码」这一交互的一致性——全屏取景、扫描框、状态与错误提示、
 * 关闭语义（关闭按钮 / 返回键 / v-model），以及 jsQR 解码循环与相机流的生命周期。
 * 解码出文本后交给 verify 回调，由使用方决定如何解析 / 校验 / 保存；组件不绑定任何业务。
 *
 * 用法：v-model:open 控制显隐；:verify="async (text) => string | null"
 *   - 返回 null / undefined 视为成功，组件自动关闭；
 *   - 返回字符串视为失败，组件显示该文案并延时恢复扫描（可继续扫码）。
 * labels 可覆盖默认通用文案（如令牌页把「二维码」改成「令牌二维码」）。
 * 真机才有 getUserMedia；不支持时走 scan.camera.unsupported，不抛异常给使用方。
-->
<script setup>
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import { useBackHandler } from "@/composables/useBackHandler";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  /** (text: string) => Promise<string | null>；null=成功关闭，string=错误文案并恢复扫描。 */
  verify: { type: Function, required: true },
  /** 覆盖默认通用文案：{ hint, preparing, busy, unsupported, ... } */
  labels: { type: Object, default: () => ({}) },
});

const emit = defineEmits(["close"]);

const preparing = ref(false);
const busy = ref(false);
const error = ref("");
const video = ref(null);

let stream = null;
let frameId = 0;
let resumeTimer = 0;
let canvas = null;
let decoder = null;

function cleanup() {
  if (frameId) cancelAnimationFrame(frameId);
  frameId = 0;
  clearTimeout(resumeTimer);
  resumeTimer = 0;
  stream?.getTracks().forEach((track) => track.stop());
  stream = null;
  if (video.value) video.value.srcObject = null;
}

function close() {
  open.value = false;
  cleanup();
  emit("close");
}

// 返回键只在该取景层打开时接管；与页面内其它弹层一样走全局栈式消费。
useBackHandler(open, close);

function resumeLater() {
  clearTimeout(resumeTimer);
  resumeTimer = setTimeout(() => {
    busy.value = false;
    if (open.value) frameId = requestAnimationFrame(decodeFrame);
  }, 1200);
}

function decodeFrame() {
  const el = video.value;
  if (!open.value || !el || busy.value) return;
  if (!el.videoWidth || !decoder) {
    frameId = requestAnimationFrame(decodeFrame);
    return;
  }

  if (!canvas) canvas = document.createElement("canvas");
  const maxEdge = Math.max(el.videoWidth, el.videoHeight);
  const scale = maxEdge > 640 ? 640 / maxEdge : 1;
  const width = Math.round(el.videoWidth * scale);
  const height = Math.round(el.videoHeight * scale);
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;

  try {
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(el, 0, 0, width, height);
    const image = ctx.getImageData(0, 0, width, height);
    const result = decoder(image.data, width, height);
    if (result?.data) {
      busy.value = true;
      error.value = "";
      Promise.resolve(props.verify(result.data))
        .then((message) => {
          if (!message) close();
          else if (open.value) {
            error.value = message;
            resumeLater();
          }
        })
        .catch((e) => {
          error.value = errorText(e);
          if (open.value) resumeLater();
        });
      return;
    }
  } catch {
    // 首帧尚未就绪时等待下一帧
  }
  frameId = requestAnimationFrame(decodeFrame);
}

async function start() {
  preparing.value = true;
  busy.value = false;
  error.value = "";

  try {
    if (!decoder) {
      const { default: jsQR } = await import("jsqr");
      decoder = jsQR;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      error.value = props.labels.unsupported || t("scan.camera.unsupported");
      return;
    }

    await nextTick();
    const media = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 }, height: { ideal: 720 } },
      audio: false,
    });
    // 权限弹窗期间用户可能已关闭取景层，避免遗留相机流。
    if (!open.value) {
      media.getTracks().forEach((track) => track.stop());
      return;
    }

    stream = media;
    video.value.srcObject = media;
    await video.value.play();
    frameId = requestAnimationFrame(decodeFrame);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    preparing.value = false;
  }
}

// 打开时启动相机，关闭时清理；KeepAlive 失活 / 卸载同样释放相机流。
watch(open, (value) => {
  if (value) start();
  else cleanup();
}, { immediate: true });
onBeforeUnmount(cleanup);
</script>

<template>
  <div v-if="open" class="sc-scanner sc-fill" role="dialog" aria-modal="true">
    <video ref="video" class="sc-scanner__video" playsinline muted autoplay></video>
    <div class="sc-scanner__overlay">
      <div class="sc-scanner__frame"></div>
      <p class="sc-scanner__hint">{{ labels.hint || $t("scan.camera.hint") }}</p>
      <p v-if="error" class="sc-scanner__error">{{ error }}</p>
      <p v-else-if="preparing" class="sc-scanner__status">{{ labels.preparing || $t("common.state.scanPreparing") }}</p>
      <p v-else-if="busy" class="sc-scanner__status">{{ labels.busy || $t("scan.camera.busy") }}</p>
      <button type="button" class="sc-scanner__close" :aria-label="$t('common.action.close')" @click="close">
        <ScIcon name="close" />
      </button>
    </div>
  </div>
</template>

<style scoped>
/* 取景层 z-index 高于全屏弹层（50）与对话框（100），保证相机画面置顶。 */
.sc-scanner {
  z-index: 1000;
  background: #000;
}

.sc-scanner__video {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.sc-scanner__overlay {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--sc-on-image);
  pointer-events: none;
}

/* @compat[webview83] 老 WebView 不支持 aspect-ratio（Chrome 88+）与 color-mix（Chrome 111+），
   先给静态宽高与 rgba 兜底，现代浏览器再以 min() / color-mix 覆盖 */
.sc-scanner__frame {
  width: 220px;
  height: 220px;
  width: min(64vw, 240px);
  height: min(64vw, 240px);
  border: 2px solid rgba(255, 255, 255, 0.85);
  border: 2px solid color-mix(in srgb, var(--sc-on-image) 85%, transparent);
  border-radius: 12px;
  box-shadow: 0 0 0 9999px var(--sc-overlay-medium);
}

.sc-scanner__hint {
  margin-top: 24px;
  padding: 0 24px;
  font-size: 14px;
  text-align: center;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6);
}

.sc-scanner__error,
.sc-scanner__status {
  max-width: calc(100vw - 48px);
  margin-top: 12px;
  padding: 6px 12px;
  border-radius: 6px;
  background: var(--sc-overlay-strong);
  font-size: 12px;
  text-align: center;
}

.sc-scanner__error {
  /* @compat[webview83] color-mix 兜底，见 .sc-scanner__frame */
  background: rgba(229, 62, 62, 0.9);
  background: color-mix(in srgb, var(--sc-error) 90%, transparent);
}

.sc-scanner__close {
  position: absolute;
  top: calc(16px + var(--inset-top));
  right: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border: 0;
  border-radius: 50%;
  background: var(--sc-overlay-strong);
  color: var(--sc-on-image);
  pointer-events: auto;
}

.sc-scanner__close svg {
  width: 24px;
  height: 24px;
}
</style>
