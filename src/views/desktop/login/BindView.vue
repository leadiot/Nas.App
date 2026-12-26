/**
* 绑定视图
*/
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScInput from "@/components/ScInput.vue";
import ServerScanDialog from "@/views/common/ServerScanDialog.vue";
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { browserOpen, getAppInfo } from "@/api";
import { bind, session } from "@/session";
import { t } from "@/i18n";
import { DEMO_WINDOWS, demoAccount, HELP_URL } from "@/links";
import { errorText } from "@/utils/format";

// 协议与条款随应用打包（public/），绑定前离线可读，也不依赖站点是否可达。
const TERMS_DOC = { key: "bind.agreement.termsTitle", src: "/terms.html" };
const PRIVACY_DOC = { key: "bind.agreement.privacyTitle", src: "/privacy.html" };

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
const serverScanOpen = ref(false);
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
    error.value = errorText(e);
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

  // 平台信息异步获取，点击时补齐，避免误用默认账户。
  const os = info.value?.os ?? (await getAppInfo().catch(() => null))?.os;
  // 不回填表单，避免用户误以为是自己输入的配置。
  await doBind(demoAccount(os, DEMO_WINDOWS));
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
    error.value = errorText(e);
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

  // 扫码库只在真正解码时加载，不进首屏包
  const { default: jsQR } = await import("jsqr");
  return jsQR(data, width, height)?.data ?? "";
}

async function scanImage(source) {
  scan.camera.busy = true;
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
    scan.error = errorText(e);
  } finally {
    scan.camera.busy = false;
  }
}

async function pickImage() {
  scan.error = "";
  let path;
  try {
    path = await pickFile({ multiple: false, filters: IMAGE_FILTERS });
  } catch (e) {
    // 权限缺失或运行时不支持时，选择框本身就会失败，要把原因留在弹窗里。
    scan.error = errorText(e);
    return;
  }
  if (typeof path !== "string" || path === "") return;

  await scanImage(convertFileSrc(path));
}

function onPaste(event) {
  if (!scan.visible || scan.camera.busy) return;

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
        <img class="bind-mark" src="/logo.png" alt="" />
        <div>
          <h1>{{ $t("bind.base.title") }}</h1>
          <p>{{ $t("bind.base.subtitle") }}</p>
        </div>
        <div v-if="isMobile" class="bind-head-actions">
          <ScButton @click="scan.visible = true">
            {{ $t("bind.scan.scan") }}
          </ScButton>
        </div>
      </div>

      <div class="bind-form">
        <label class="bind-field">
          <span>{{ $t("bind.form.host") }}</span>
          <ScInputGroup class="host-group">
            <ScInput v-model="form.host" prefix-icon="globe" :placeholder="$t('bind.form.hostPlaceholder')" autocomplete="off" />
            <ScButton :title="$t('server.scan.lan')" @click="serverScanOpen = true">
              {{ $t("server.scan.action") }}
            </ScButton>
          </ScInputGroup>
        </label>

        <label class="bind-field">
          <span>{{ $t("common.field.terminalCodes") }}</span>
          <ScInput v-model="form.codes" prefix-icon="devices" maxlength="12" :placeholder="$t('bind.form.codesPlaceholder')"
            autocomplete="off" />
        </label>

        <label class="bind-field" @keyup.enter="submit">
          <span>{{ $t("bind.form.pass") }}</span>
          <ScInput v-model="form.pass" prefix-icon="lock" type="password" maxlength="16"
            :placeholder="$t('bind.form.passPlaceholder')" autocomplete="off" />
        </label>

        <div v-if="error || session.error" class="bind-error">
          {{ error || session.error }}
        </div>

        <div class="bind-agree">
          <input id="bind-agree" v-model="agree" type="checkbox" />
          <label for="bind-agree" class="bind-agree-text">
            <span>{{ $t("bind.agreement.agree") }}</span>
            <button type="button" class="link-btn" @click="openDoc(TERMS_DOC)">{{ $t("common.link.terms") }}</button>
            <span>{{ $t("bind.agreement.and") }}</span>
            <button type="button" class="link-btn" @click="openDoc(PRIVACY_DOC)">{{ $t("bind.agreement.privacy") }}</button>
          </label>
        </div>

        <ScButton type="primary" class="bind-submit" :disabled="!canSubmit" :loading="submitting" :aria-busy="submitting" @click="submit">
          {{ submitting ? $t("bind.form.submitting") : $t("bind.form.submit") }}
        </ScButton>

        <div class="bind-foot">
          <button type="button" class="link-btn" :disabled="submitting" @click="useDemo">
            {{ $t("bind.agreement.demo") }}
          </button>
          <span class="bind-split">|</span>
          <button type="button" class="link-btn" @click="openLink(HELP_URL)">{{ $t("common.action.help") }}</button>
        </div>
      </div>

      <p v-if="version" class="bind-hint">{{ version }}</p>
    </div>

    <ScDialog :open="scan.visible" :title='$t("bind.scan.title")' width="320px" @close="scan.visible = false">
      <p class="dialog-text">{{ $t("bind.scan.hint") }}</p>

      <div v-if="scan.error" class="bind-error">{{ scan.error }}</div>
      <template #actions>
        <ScButton :disabled="scan.camera.busy" @click="scan.visible = false">
          {{ $t("common.action.close") }}
        </ScButton>
        <ScButton type="primary" :disabled="scan.camera.busy" @click="pickImage">
          {{ scan.camera.busy ? $t("bind.scan.busy") : $t("bind.scan.pick") }}
        </ScButton>
      </template>
    </ScDialog>

    <ServerScanDialog v-model:open="serverScanOpen" @select="(host) => (form.host = host)" />

    <ScDialog :open="doc.visible" :title='$t(doc.key)' width="620px" @close="doc.visible = false">
      <iframe class="bind-doc" :src="doc.src" :title="$t(doc.key)" />
      <template #actions>
        <ScButton type="primary" @click="doc.visible = false">
          {{ $t("common.action.close") }}
        </ScButton>
      </template>
    </ScDialog>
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
    radial-gradient(circle at 20% 15%, var(--bg-glow-1) 0, transparent 45%),
    radial-gradient(circle at 85% 85%, var(--bg-glow-2) 0, transparent 50%), var(--bg);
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
  flex: none;
  width: 34px;
  height: 34px;
  border-radius: 9px;
  object-fit: contain;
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

.bind-head-actions {
  display: flex;
  flex: none;
  gap: 8px;
  margin-left: auto;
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

.bind-field .sc-input {
  height: 36px;
}

.host-group {
  width: 100%;
}

.host-group > .sc-input {
  flex: 1;
  min-width: 0;
}

.host-group > .sc-button {
  flex: none;
  height: 36px;
}

.bind-error {
  padding: 8px 10px;
  border: 1px solid var(--danger-border);
  border-radius: 6px;
  background: var(--danger-soft);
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
  accent-color: var(--sc-primary);
}

.bind-agree-text {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
  line-height: 1.5;
  cursor: pointer;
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
