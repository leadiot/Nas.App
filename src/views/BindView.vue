/**
* 绑定视图
*/
<script setup>
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import jsQR from "jsqr";
import { browserOpen, getAppInfo } from "@/api";
import { bind, session } from "@/session";
import { t } from "@/i18n";

// 演示账户指向公共只读服务，走的是和手工输入完全一样的绑定流程。
const DEMO = { host: "demo.c-nas.net", codes: "T10000000010", pass: "l8mm0pjmnctft7u2" };

const HELP_URL = "http://www.c-nas.net/help.html";
// 协议与条款随应用打包（public/），绑定前离线可读，也不依赖站点是否可达。
const TERMS_DOC = { key: "bind.termsTitle", src: "/terms.html" };
const PRIVACY_DOC = { key: "bind.privacyTitle", src: "/privacy.html" };

const IMAGE_FILTERS = [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp", "bmp"] }];

const form = reactive({
  host: session.info?.host ?? "",
  codes: "",
  pass: "",
});

const submitting = ref(false);
const error = ref("");
const agree = ref(false);
const info = ref(null);
const scan = reactive({ visible: false, busy: false, error: "" });
const doc = reactive({ visible: false, key: TERMS_DOC.key, src: TERMS_DOC.src });

const canSubmit = computed(
  () => form.host.trim() !== "" && form.codes.trim() !== "" && form.pass !== "" && !submitting.value,
);

const version = computed(() => (info.value ? `${info.value.name} ${info.value.version}` : ""));
// 扫码只对移动端开放：手机能直接对准二维码，桌面端仍然手工输入。
const isMobile = computed(() => ["android", "ios"].includes(info.value?.os));

function validate() {
  if (!agree.value) return t("bind.error.agree");
  if (form.host.trim() === "") return t("bind.error.host");
  if (form.codes.trim().length !== 12) return t("bind.error.codes");
  if (form.pass.length !== 16) return t("bind.error.pass");

  return "";
}

async function doBind(input) {
  submitting.value = true;
  error.value = "";
  try {
    await bind(input);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    submitting.value = false;
  }
}

async function submit() {
  const message = validate();
  if (message) {
    error.value = message;
    return;
  }

  await doBind({ host: form.host.trim(), codes: form.codes.trim(), pass: form.pass });
}

async function useDemo() {
  // 演示参数自带，只受协议勾选约束，不检查空表单。
  if (!agree.value) {
    error.value = t("bind.error.agree");
    return;
  }

  // 不回填表单，避免用户误以为是自己输入的配置。
  await doBind(DEMO);
}

function openDoc(target) {
  doc.key = target.key;
  doc.src = target.src;
  doc.visible = true;
}

async function openLink(url) {
  error.value = "";
  try {
    await browserOpen(url);
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  }
}

/**
 * 二维码内容形如 `服务地址;设备码;设备密码`，与网页端生成的一致；
 * 位数不符即视为非绑定二维码，不把可疑内容送进绑定流程。
 */
function parseQr(text) {
  const parts = String(text).split(";").map((part) => part.trim());
  if (parts.length !== 3 || parts.some((part) => part === "")) return null;
  const [host, codes, pass] = parts;
  if (codes.length !== 12 || pass.length !== 16) return null;

  return { host, codes, pass };
}

async function readQr(source) {
  const blob = await fetch(source).then((response) => response.blob());
  const bitmap = await createImageBitmap(blob);
  const canvas = document.createElement("canvas");
  canvas.width = bitmap.width;
  canvas.height = bitmap.height;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close?.();

  const { data, width, height } = ctx.getImageData(0, 0, canvas.width, canvas.height);

  return jsQR(data, width, height)?.data ?? "";
}

async function scanImage(source) {
  scan.busy = true;
  scan.error = "";
  try {
    const text = await readQr(source);
    const parsed = text ? parseQr(text) : null;
    if (!text) scan.error = t("bind.scan.none");
    else if (!parsed) scan.error = t("bind.scan.bad");
    else {
      Object.assign(form, parsed);
      scan.visible = false;
      error.value = "";
    }
  } catch (e) {
    scan.error = e instanceof Error ? e.message : String(e);
  } finally {
    scan.busy = false;
  }
}

async function pickImage() {
  scan.error = "";
  let path;
  try {
    path = await pickFile({ multiple: false, filters: IMAGE_FILTERS });
  } catch (e) {
    // 权限缺失或运行时不支持时，选择框本身就会失败，要把原因留在弹窗里。
    scan.error = e instanceof Error ? e.message : String(e);
    return;
  }
  if (typeof path !== "string" || path === "") return;

  await scanImage(convertFileSrc(path));
}

function onPaste(event) {
  if (!scan.visible || scan.busy) return;

  const file = Array.from(event.clipboardData?.files ?? []).find((item) => item.type.startsWith("image/"));
  if (!file) return;
  event.preventDefault();

  const url = URL.createObjectURL(file);
  scanImage(url).finally(() => URL.revokeObjectURL(url));
}

onMounted(() => {
  window.addEventListener("paste", onPaste);

  // 应用信息只用于版本号与平台判断，取不到就按桌面端处理，不该干扰绑定。
  getAppInfo()
    .then((app) => {
      info.value = app;
    })
    .catch(() => {});
});
onBeforeUnmount(() => window.removeEventListener("paste", onPaste));
</script>

<template>
  <div class="bind">
    <div class="bind-card">
      <div class="bind-head">
        <span class="bind-mark">N</span>
        <div>
          <h1>{{ $t("bind.title") }}</h1>
          <p>{{ $t("bind.subtitle") }}</p>
        </div>
        <button v-if="isMobile" type="button" class="btn bind-scan" @click="scan.visible = true">
          {{ $t("bind.scan") }}
        </button>
      </div>

      <div class="bind-form">
        <label class="bind-field">
          <span>{{ $t("bind.host") }}</span>
          <input v-model="form.host" class="input" :placeholder="$t('bind.hostPlaceholder')" autocomplete="off" />
        </label>

        <label class="bind-field">
          <span>{{ $t("bind.codes") }}</span>
          <input v-model="form.codes" class="input" maxlength="12" :placeholder="$t('bind.codesPlaceholder')"
            autocomplete="off" />
        </label>

        <label class="bind-field">
          <span>{{ $t("bind.pass") }}</span>
          <input v-model="form.pass" class="input" type="password" maxlength="16"
            :placeholder="$t('bind.passPlaceholder')" autocomplete="off" @keyup.enter="submit" />
        </label>

        <div v-if="error || session.error" class="bind-error">
          {{ error || session.error }}
        </div>

        <div class="bind-agree">
          <input id="bind-agree" v-model="agree" type="checkbox" />
          <label for="bind-agree" class="bind-agree-text">
            <span>{{ $t("bind.agree") }}</span>
            <button type="button" class="bind-link" @click="openDoc(TERMS_DOC)">{{ $t("bind.terms") }}</button>
            <span>{{ $t("bind.and") }}</span>
            <button type="button" class="bind-link" @click="openDoc(PRIVACY_DOC)">{{ $t("bind.privacy") }}</button>
          </label>
        </div>

        <button type="button" class="btn primary bind-submit" :disabled="!canSubmit" @click="submit">
          {{ submitting ? $t("bind.submitting") : $t("bind.submit") }}
        </button>

        <div class="bind-foot">
          <button type="button" class="bind-link" :disabled="submitting" @click="useDemo">
            {{ $t("bind.demo") }}
          </button>
          <span class="bind-split">|</span>
          <button type="button" class="bind-link" @click="openLink(HELP_URL)">{{ $t("bind.help") }}</button>
        </div>
      </div>

      <p v-if="version" class="bind-hint">{{ version }}</p>
    </div>

    <div v-if="scan.visible" class="dialog-mask" @click.self="scan.visible = false">
      <div class="dialog bind-scan-dialog">
        <h3 class="dialog-title">{{ $t("bind.scanTitle") }}</h3>
        <p class="dialog-text">{{ $t("bind.scanHint") }}</p>

        <div v-if="scan.error" class="bind-error">{{ scan.error }}</div>

        <div class="dialog-actions">
          <button type="button" class="btn" :disabled="scan.busy" @click="scan.visible = false">
            {{ $t("bind.close") }}
          </button>
          <button type="button" class="btn primary" :disabled="scan.busy" @click="pickImage">
            {{ scan.busy ? $t("bind.scanBusy") : $t("bind.scanPick") }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="doc.visible" class="dialog-mask" @click.self="doc.visible = false">
      <div class="dialog bind-doc-dialog">
        <h3 class="dialog-title">{{ $t(doc.key) }}</h3>
        <iframe class="bind-doc" :src="doc.src" :title="$t(doc.key)" />
        <div class="dialog-actions">
          <button type="button" class="btn primary" @click="doc.visible = false">
            {{ $t("bind.close") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.bind {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  padding: 24px;
  background:
    radial-gradient(circle at 20% 15%, #eaf1fe 0, transparent 45%),
    radial-gradient(circle at 85% 85%, #eef3f9 0, transparent 50%), var(--bg);
}

.bind-card {
  width: 400px;
  padding: 28px 28px 22px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--panel);
  box-shadow: 0 12px 32px rgba(31, 36, 48, 0.08);
}

.bind-head {
  display: flex;
  gap: 12px;
  align-items: flex-start;
  margin-bottom: 22px;
}

.bind-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  flex: none;
  border-radius: 9px;
  background: var(--accent);
  color: #ffffff;
  font-weight: 700;
}

.bind-head h1 {
  font-size: 18px;
  font-weight: 600;
}

.bind-head p {
  margin-top: 2px;
  font-size: 12px;
  color: var(--muted);
}

.bind-scan {
  margin-left: auto;
  flex: none;
}

.bind-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.bind-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
  color: var(--text-soft);
}

.bind-field .input {
  height: 36px;
}

.bind-error {
  padding: 8px 10px;
  border: 1px solid #f3c9c9;
  border-radius: 6px;
  background: #fdf1f1;
  color: var(--danger);
  font-size: 12px;
  word-break: break-all;
}

.bind-agree {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  font-size: 12px;
  color: var(--text-soft);
}

.bind-agree input {
  margin-top: 2px;
  accent-color: var(--accent);
}

.bind-agree-text {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  line-height: 1.5;
  cursor: pointer;
}

.bind-link {
  padding: 0;
  border: none;
  background: none;
  color: var(--accent);
  font-size: inherit;
  cursor: pointer;
}

.bind-link:hover {
  text-decoration: underline;
}

.bind-link:disabled {
  color: var(--muted);
  cursor: default;
  text-decoration: none;
}

.bind-submit {
  height: 36px;
  justify-content: center;
}

.bind-foot {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  font-size: 12px;
}

.bind-split {
  color: var(--border);
}

.bind-scan-dialog {
  width: 320px;
}

.dialog.bind-doc-dialog {
  display: flex;
  flex-direction: column;
  width: 620px;
}

.bind-doc {
  flex: none;
  width: 100%;
  height: 58vh;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
}

.bind-hint {
  margin-top: 16px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.5;
  text-align: center;
}
</style>
