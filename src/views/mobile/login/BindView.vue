<!--
 * 移动端绑定页面，对应 Nas.Android BindActivity（actionBar.hide() 无顶栏）。
 * 布局：Logo 72 + 应用名 + 三段圆角输入 + 协议勾选 + 绑定按钮 + 扫码/演示
 * + 帮助链接 + 版本号底注。扫码走 WebView getUserMedia + 后置相机实时取帧。
 -->
<script setup>
import { onBeforeUnmount, reactive, ref } from "vue";
import jsQR from "jsqr";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import { browserOpen, getAppInfo } from "@/api";
import { bind, session } from "@/session";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

// 演示账户指向公共只读服务，走的是和手工输入完全一样的绑定流程。
const DEMO = { host: "demo.c-nas.net", codes: "T10000000010", pass: "l8mm0pjmnctft7u2" };
const HELP_URL = "http://www.c-nas.net/help.html";
const TERMS_DOC = { key: "bind.termsTitle", src: "/terms.html" };
const PRIVACY_DOC = { key: "bind.privacyTitle", src: "/privacy.html" };

const form = reactive({ host: "", codes: "", pass: "" });
const submitting = ref(false);
const localError = ref("");
const agree = ref(false);
const version = ref("");
const doc = ref(null);

/** 相机直扫：用 MediaStream + requestAnimationFrame 逐帧 jsQR */
const scan = reactive({
  visible: false,
  preparing: false,
  error: "",
  /** @type {MediaStream | null} */
  stream: null,
  rafId: 0,
  /** @type {HTMLCanvasElement | null} */
  canvas: null,
});

let videoEl = null;
let boundScanFrame = null;

function validate() {
  if (!agree.value) return t("bind.error.agree");
  if (!form.host.trim()) return t("bind.error.host");
  if (form.codes.trim().length !== 12) return t("bind.error.codes");
  if (form.pass.length !== 16) return t("bind.error.pass");
  return "";
}

async function doBind(input) {
  localError.value = "";
  submitting.value = true;
  try {
    await bind(input);
  } catch (e) {
    localError.value = errorText(e);
  } finally {
    submitting.value = false;
  }
}

async function submit() {
  const message = validate();
  if (message) {
    localError.value = message;
    return;
  }
  await doBind({ host: form.host.trim(), codes: form.codes.trim(), pass: form.pass });
}

async function useDemo() {
  if (!agree.value) {
    localError.value = t("bind.error.agree");
    return;
  }
  await doBind(DEMO);
}

function openDoc(target) {
  doc.value = { title: t(target.key), src: target.src };
}

async function openHelp() {
  try {
    await browserOpen(HELP_URL);
  } catch (e) {
    localError.value = errorText(e);
  }
}

/** 原生扫码解析：host;codes;pass 三段，codes 12 位、pass 16 位。 */
function parseQr(text) {
  const parts = String(text).split(";").map((part) => part.trim());
  if (parts.length !== 3 || parts.some((part) => part === "")) return null;
  const [host, codes, pass] = parts;
  if (codes.length !== 12 || pass.length !== 16) return null;
  return { host, codes, pass };
}

function cleanupScan() {
  if (scan.rafId) cancelAnimationFrame(scan.rafId);
  scan.rafId = 0;
  if (scan.stream) {
    scan.stream.getTracks().forEach((track) => track.stop());
    scan.stream = null;
  }
  if (videoEl) {
    videoEl.srcObject = null;
    videoEl = null;
  }
}

function scanFrame() {
  if (!videoEl || videoEl.videoWidth === 0) {
    scan.rafId = requestAnimationFrame(scanFrame);
    return;
  }
  if (!scan.canvas) scan.canvas = document.createElement("canvas");
  const { videoWidth: w, videoHeight: h } = videoEl;
  // 降采样到 640px 以内加速识别
  const maxEdge = Math.max(w, h);
  const scale = maxEdge > 640 ? 640 / maxEdge : 1;
  const cw = Math.round(w * scale);
  const ch = Math.round(h * scale);
  if (scan.canvas.width !== cw) scan.canvas.width = cw;
  if (scan.canvas.height !== ch) scan.canvas.height = ch;
  const ctx = scan.canvas.getContext("2d", { willReadFrequently: true });
  ctx.drawImage(videoEl, 0, 0, cw, ch);
  try {
    const { data, width, height } = ctx.getImageData(0, 0, cw, ch);
    const result = jsQR(data, width, height);
    if (result?.data) {
      const parsed = parseQr(result.data);
      if (parsed) {
        Object.assign(form, parsed);
        closeScan();
        localError.value = "";
        return;
      }
    }
  } catch {
    // canvas 还没准备好时跳过
  }
  scan.rafId = requestAnimationFrame(scanFrame);
}

async function openScan() {
  scan.visible = true;
  scan.preparing = true;
  scan.error = "";
  try {
    if (!navigator.mediaDevices?.getUserMedia) {
      scan.error = t("bind.scanUnsupported");
      scan.preparing = false;
      return;
    }
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 }, height: { ideal: 720 } },
      audio: false,
    });
    scan.stream = stream;
    // video 元素在模板里，等待下一帧挂载后再 attach
    await new Promise((resolve) => setTimeout(resolve, 80));
    videoEl = document.getElementById("bind-scan-video");
    if (!videoEl) {
      cleanupScan();
      scan.error = t("bind.scanBusy");
      scan.preparing = false;
      return;
    }
    videoEl.srcObject = stream;
    try { await videoEl.play(); } catch {}
    boundScanFrame = scanFrame.bind();
    scan.rafId = requestAnimationFrame(boundScanFrame);
  } catch (e) {
    cleanupScan();
    scan.error = errorText(e);
  } finally {
    scan.preparing = false;
  }
}

function closeScan() {
  cleanupScan();
  scan.visible = false;
}

async function loadVersion() {
  try {
    const info = await getAppInfo();
    version.value = info?.version ? `v${info.version}` : "";
  } catch {
    version.value = "";
  }
}
loadVersion();

const canSubmit = () => form.host.trim() && form.codes.trim() && form.pass && !submitting.value;

onBeforeUnmount(() => {
  cleanupScan();
});
</script>

<template>
  <div class="bind-page">
    <div class="bind-scroll">
      <div class="bind-inner">
        <span class="bind-logo">N</span>
        <h1 class="bind-app-name">{{ $t("app.name", $t("bind.title")) }}</h1>

        <label class="bind-field">
          <input v-model="form.host" class="bind-input" :placeholder="$t('bind.hostPlaceholder')" maxlength="64"
            autocapitalize="none" autocomplete="off" />
        </label>
        <label class="bind-field">
          <input v-model="form.codes" class="bind-input" :placeholder="$t('bind.codesPlaceholder')" maxlength="12"
            autocapitalize="characters" autocomplete="off" />
        </label>
        <label class="bind-field">
          <input v-model="form.pass" class="bind-input" type="password" :placeholder="$t('bind.passPlaceholder')"
            maxlength="16" autocomplete="off" @keyup.enter="submit" />
        </label>

        <label class="bind-agree">
          <input v-model="agree" type="checkbox" class="bind-agree-box" />
          <span class="bind-agree-text">
            <span>{{ $t("bind.agree") }}</span>
            <button type="button" class="bind-inline" @click="openDoc(TERMS_DOC)">{{ $t("bind.terms") }}</button>
            <span>{{ $t("bind.and") }}</span>
            <button type="button" class="bind-inline" @click="openDoc(PRIVACY_DOC)">{{ $t("bind.privacy") }}</button>
          </span>
        </label>

        <p v-if="localError || session.error" class="bind-error">
          {{ localError || session.error }}
        </p>

        <button type="button" class="bind-btn" :disabled="!canSubmit()" @click="submit">
          {{ submitting ? $t("bind.submitting") : $t("bind.submit") }}
        </button>

        <div class="bind-links">
          <button type="button" class="bind-link" :disabled="submitting" @click="openScan">
            {{ $t("bind.scan") }}
          </button>
          <span class="bind-split">|</span>
          <button type="button" class="bind-link" :disabled="submitting" @click="useDemo">
            {{ $t("bind.demo") }}
          </button>
        </div>
      </div>
    </div>

    <div class="bind-bottom">
      <button type="button" class="bind-link" @click="openHelp">{{ $t("bind.help") }}</button>
      <span v-if="version" class="bind-version">{{ version }}</span>
    </div>

    <!-- 相机直扫弹窗：整屏 video 预览 + 居中扫描框 -->
    <div v-if="scan.visible" class="scan-mask" @click.self="closeScan">
      <video id="bind-scan-video" class="scan-video" playsinline muted autoplay></video>
      <div class="scan-overlay">
        <div class="scan-corner">
          <span class="scan-frame"></span>
        </div>
        <p class="scan-hint">{{ $t("bind.scanHint") }}</p>
        <p v-if="scan.error" class="scan-error">{{ scan.error }}</p>
        <button type="button" class="scan-close" @click="closeScan">{{ $t("bind.close") }}</button>
        <p v-if="scan.preparing" class="scan-prepare">{{ $t("bind.scanPreparing") }}</p>
      </div>
    </div>

    <MobileDocViewer v-if="doc" :title="doc.title" :src="doc.src" @close="doc = null" />
  </div>
</template>

<style scoped>
/* 对应原生 activity_bind.xml：ScrollView + 全屏无顶栏，左右 padding_xxxlarge=24dp */
.bind-page {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg);
}

.bind-scroll {
  flex: 1;
  overflow-y: auto;
}

.bind-inner {
  display: flex;
  flex-direction: column;
  max-width: 360px;
  margin: 0 auto;
  padding: 40px 24px 24px;
}

.bind-logo {
  width: 72px;
  height: 72px;
  align-self: center;
  border-radius: 16px;
  background: var(--brand);
  color: #fff;
  font-size: 36px;
  font-weight: 700;
  line-height: 72px;
  text-align: center;
}

/* 原生 TextAppearance.App.Headline：20sp 粗体 */
.bind-app-name {
  margin: 16px 0 24px;
  color: var(--text);
  font-size: 20px;
  font-weight: 700;
  text-align: center;
}

/* 原生 bg_scm_select 是圆角 8dp 描边；input_height = 48dp */
.bind-field {
  display: block;
  margin-bottom: 12px;
}

.bind-input {
  width: 100%;
  height: 48px;
  padding: 0 16px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
}

.bind-input:focus {
  border-color: var(--brand);
  outline: none;
}

/* 协议勾选：自定义方形，居中对齐第一行文字 */
.bind-agree {
  --box-size: 16px;
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 16px 0 4px;
  font-size: 12px;
  color: var(--text-soft);
  line-height: 1.6;
}

.bind-agree-box {
  position: relative;
  flex: none;
  width: var(--box-size);
  height: var(--box-size);
  margin: 0;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: 3px;
  background: var(--panel);
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
  transition: background-color .15s, border-color .15s;
}

.bind-agree-box:checked {
  border-color: var(--brand);
  background: var(--brand);
}

.bind-agree-box:checked::after {
  content: "";
  position: absolute;
  left: 4px;
  top: 1px;
  width: 5px;
  height: 9px;
  border: solid #fff;
  border-width: 0 2px 2px 0;
  transform: rotate(45deg);
}

.bind-agree-box:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--brand) 40%, transparent);
  outline-offset: 2px;
}

.bind-agree-text {
  flex: 1;
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
}

.bind-inline {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--brand);
  font: inherit;
  line-height: inherit;
  text-decoration: none;
}

.bind-error {
  margin: 8px 0 4px;
  padding: 10px 12px;
  border: 1px solid var(--danger-border);
  border-radius: 8px;
  background: var(--danger-soft);
  color: var(--danger);
  font-size: 12px;
  line-height: 1.5;
  word-break: break-all;
}

/* 原生 button_height_large = 48dp，主按钮 text_size_title */
.bind-btn {
  height: 48px;
  margin-top: 12px;
  border: 0;
  border-radius: 8px;
  background: var(--brand);
  color: #fff;
  font-size: 16px;
  font-weight: 600;
}

.bind-btn:disabled {
  opacity: 0.5;
}

/* 原生 bt_bind 下方 tv_scan + tv_demo 左右分布 */
.bind-links {
  display: flex;
  justify-content: center;
  align-items: center;
  gap: 8px;
  margin-top: 16px;
}

/* 原生 text_link / text_secondary；text_size_body=14sp */
.bind-link {
  border: 0;
  background: transparent;
  color: var(--text-soft);
  font-size: 14px;
  padding: 4px 8px;
}

.bind-link:active {
  color: var(--brand);
}

.bind-split {
  color: var(--border);
}

/* 底部帮助 + 版本号；原生 DividerStyle 在 ll_links 上方 */
.bind-bottom {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 12px 16px calc(12px + var(--inset-bottom));
  border-top: 1px solid var(--border);
}

.bind-version {
  color: var(--text-soft);
  font-size: 12px;
}

/* ===== 相机直扫 ===== */
.scan-mask {
  position: fixed;
  inset: 0;
  z-index: 1000;
  background: #000;
}

.scan-video {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.scan-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: #fff;
}

.scan-corner {
  position: relative;
  width: 220px;
  height: 220px;
  box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.45);
  border-radius: 12px;
}

.scan-frame {
  position: absolute;
  inset: 0;
  border-radius: 12px;
  border: 2px solid rgba(255, 255, 255, 0.7);
}

/* 四角高亮 */
.scan-frame::before,
.scan-frame::after,
.scan-frame > * { display: none; }
.scan-corner::before,
.scan-corner::after,
.scan-corner > * { display: none; }

.scan-hint {
  margin-top: 24px;
  padding: 0 24px;
  font-size: 14px;
  text-align: center;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.6);
}

.scan-error {
  margin-top: 8px;
  padding: 8px 12px;
  background: rgba(229, 62, 62, 0.85);
  border-radius: 6px;
  font-size: 12px;
}

.scan-close {
  position: absolute;
  right: 16px;
  top: calc(16px + var(--inset-top, 0px));
  width: 44px;
  height: 44px;
  border: 0;
  border-radius: 22px;
  background: rgba(0, 0, 0, 0.45);
  color: #fff;
  font-size: 14px;
}

.scan-prepare {
  position: absolute;
  bottom: calc(48px + var(--inset-bottom, 0px));
  left: 0;
  right: 0;
  margin: 0;
  font-size: 13px;
  text-align: center;
  color: rgba(255, 255, 255, 0.7);
}
</style>
