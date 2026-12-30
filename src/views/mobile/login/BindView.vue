<!--
 * 移动端绑定页面，对应 Nas.Android BindActivity（actionBar.hide() 无顶栏）。
 * 布局：Logo 72 + 应用名 + 三段圆角输入 + 协议勾选 + 绑定按钮 + 扫码/演示
 * + 帮助链接 + 版本号底注。扫码走 WebView getUserMedia + 后置相机实时取帧。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScInput from "@/components/ScInput.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScScanner from "@/components/ScScanner.vue";
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import ServerScanDialog from "@/views/common/ServerScanDialog.vue";
import MobileDocViewer from "@/components/MobileDocViewer.vue";
import { browserOpen, getAppInfo } from "@/api";
import { bind, session } from "@/session";
import { consumeBack } from "@/composables/useBackHandler";
import { showToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { DEMO_ANDROID, demoAccount, HELP_URL } from "@/links";
import { errorText } from "@/utils/format";

const TERMS_DOC = { key: "bind.agreement.termsTitle", src: "/terms.html" };
const PRIVACY_DOC = { key: "bind.agreement.privacyTitle", src: "/privacy.html" };

const form = reactive({ host: "", codes: "", pass: "" });
const submitting = ref(false);
const agree = ref(false);
const version = ref("");
const os = ref("");
const doc = ref(null);
const serverScanOpen = ref(false);
const scanVisible = ref(false);

// 绑定页直接挂在 App.vue 下（不经过 MobileLayout），补一条系统返回键桥接，
// 让 ScScanner / ScDialog 的 useBackHandler 在这里同样生效；无弹层时交还系统默认返回。
function onSystemBack() {
  return consumeBack();
}

// 从主流程回到绑定页时（如离线宽限期已过需联网验证）提示原因；正常未绑定/凭证失效不提示。
onMounted(() => {
  window.__nasHandleBack = onSystemBack;
  if (session.error) {
    showToast(session.error);
  }
});

onBeforeUnmount(() => {
  if (window.__nasHandleBack === onSystemBack) {
    delete window.__nasHandleBack;
  }
});

const scanLabels = computed(() => ({
  hint: t("bind.scan.hint"),
  unsupported: t("bind.scan.unsupported"),
  busy: t("bind.scan.busy"),
}));

function validate() {
  if (!agree.value) return t("bind.error.agree");
  if (!form.host.trim()) return t("bind.error.host");
  if (form.codes.trim().length !== 12) return t("bind.error.codes");
  if (form.pass.length !== 16) return t("bind.error.pass");
  return "";
}

async function doBind(input) {
  submitting.value = true;
  try {
    await bind(input);
  } catch (e) {
    showToast(errorText(e));
  } finally {
    submitting.value = false;
  }
}

async function submit() {
  const message = validate();
  if (message) {
    showToast(message);
    return;
  }
  await doBind({ host: form.host.trim(), codes: form.codes.trim(), pass: form.pass });
}

async function useDemo() {
  // 平台信息异步获取，点击时补齐，避免误用默认账户。
  const currentOs = os.value || (await getAppInfo().catch(() => null))?.os;
  // 仅填充演示账户到输入框，由用户勾选协议后点击绑定按钮提交
  Object.assign(form, demoAccount(currentOs, DEMO_ANDROID));
}

function openDoc(target) {
  doc.value = { title: t(target.key), src: target.src };
}

async function openHelp() {
  try {
    await browserOpen(HELP_URL);
  } catch (e) {
    showToast(errorText(e));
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

// ScScanner 的成功/失败契约：返回 null 视为识别成功（组件自动关闭取景层），
// 返回文案则显示并延时恢复扫描。
async function verifyScanned(text) {
  const parsed = parseQr(text);
  if (!parsed) return t("bind.scan.bad");
  Object.assign(form, parsed);
  // 原生 scanResult：解析校验通过后直接调用 bindAction
  doBind(parsed);
  return null;
}

function openScan() {
  // 原生 scanAction：启动相机前先校验协议勾选
  if (!agree.value) {
    showToast(t("bind.error.agree"));
    return;
  }
  scanVisible.value = true;
}

async function loadVersion() {
  try {
    const info = await getAppInfo();
    os.value = info?.os ?? "";
    version.value = info?.version ? `v${info.version}` : "";
  } catch {
    version.value = "";
  }
}
loadVersion();

const canSubmit = () => form.host.trim() && form.codes.trim() && form.pass && !submitting.value;
</script>

<template>
  <div class="bind-page sc-fill">
    <div class="bind-scroll">
      <div class="bind-inner">
        <img class="bind-logo" src="/logo.png" :alt="$t('app.base.name', $t('bind.base.title'))" />
        <h1 class="bind-app-name">{{ $t("app.base.name", $t("bind.base.title")) }}</h1>

        <label class="bind-field">
          <ScInputGroup class="host-group">
            <ScInput v-model="form.host" prefix-icon="globe" :placeholder="$t('bind.form.hostPlaceholder')" maxlength="64"
              autocapitalize="none" autocomplete="off" />
            <ScButton :title="$t('server.scan.lan')" :disabled="submitting" @click="serverScanOpen = true">
              {{ $t("server.scan.action") }}
            </ScButton>
          </ScInputGroup>
        </label>
        <label class="bind-field">
          <ScInput v-model="form.codes" prefix-icon="devices" :placeholder="$t('bind.form.codesPlaceholder')" maxlength="12"
            autocapitalize="characters" autocomplete="off" />
        </label>
        <label class="bind-field" @keyup.enter="submit">
          <ScInput v-model="form.pass" prefix-icon="lock" type="password" :placeholder="$t('bind.form.passPlaceholder')"
            maxlength="16" autocomplete="off" />
        </label>

        <label class="bind-agree">
          <input v-model="agree" type="checkbox" class="bind-agree-box" />
          <span class="bind-agree-text">
            <span>{{ $t("bind.agreement.agree") }}</span>
            <button type="button" class="bind-inline" @click="openDoc(TERMS_DOC)">{{ $t("common.link.terms") }}</button>
            <span>{{ $t("bind.agreement.and") }}</span>
            <button type="button" class="bind-inline" @click="openDoc(PRIVACY_DOC)">{{ $t("bind.agreement.privacy") }}</button>
          </span>
        </label>

        <ScButton type="primary" block class="bind-btn" :disabled="!canSubmit()" :loading="submitting" :aria-busy="submitting" @click="submit">
          {{ submitting ? $t("bind.form.submitting") : $t("bind.form.submit") }}
        </ScButton>

        <div class="bind-actions">
          <button type="button" class="bind-scan" :disabled="submitting" @click="openScan">
            <ScIcon name="line_scan" :size="16" />
            <span>{{ $t("bind.scan.scan") }}</span>
          </button>
          <button type="button" class="bind-demo" :disabled="submitting" @click="useDemo">
            {{ $t("bind.agreement.demo") }}
          </button>
        </div>
      </div>
    </div>

    <div class="bind-bottom">
      <button type="button" class="bind-help" @click="openHelp">{{ $t("common.action.help") }}</button>
      <div class="bind-divider"></div>
      <span v-if="version" class="bind-version">{{ version }}</span>
    </div>

    <!-- 相机直扫：取景层由 ScScanner 内聚，解析 / 绑定走 verifyScanned -->
    <ScScanner v-model:open="scanVisible" :verify="verifyScanned" :labels="scanLabels" />

    <MobileDocViewer v-if="doc" :title="doc.title" :src="doc.src" @close="doc = null" />

    <ServerScanDialog v-model:open="serverScanOpen" @select="(host) => (form.host = host)" />
  </div>
</template>

<style scoped>
/* 对应原生 activity_bind.xml：ScrollView + 全屏无顶栏，左右 padding_xxxlarge=32dp */
.bind-page {
  display: flex;
  flex-direction: column;
  background: var(--bg);
}

.bind-scroll {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
}

.bind-inner {
  display: flex;
  flex-direction: column;
  width: 100%;
  max-width: 360px;
  /* 垂直方向弹性居中；内容超出一屏时 auto 外边距自动归零，仍可从头滚动 */
  margin: auto;
  /* 原生：左右 32dp；顶部叠加系统栏安全区，避免 edge-to-edge 下 Logo 贴状态栏 */
  padding: calc(24px + var(--inset-top, 0px)) 32px 24px;
}

.bind-logo {
  width: 72px;
  height: 72px;
  align-self: center;
  border-radius: 16px;
  object-fit: contain;
}

/* 原生 TextAppearance.App.Headline：20sp 粗体；logo→name=spacing_large 12dp，name→host=24dp */
.bind-app-name {
  margin: 12px 0 24px;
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

.bind-field .sc-input {
  width: 100%;
  height: 48px;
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
  height: 48px;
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
  border-color: var(--sc-primary);
  background: var(--sc-primary);
}

.bind-agree-box:checked::after {
  content: "";
  position: absolute;
  left: 4px;
  top: 1px;
  width: 5px;
  height: 9px;
  border: solid var(--sc-on-primary);
  border-width: 0 2px 2px 0;
  transform: rotate(45deg);
}

.bind-agree-box:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--sc-primary) 40%, transparent);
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
  color: var(--sc-primary);
  font: inherit;
  line-height: inherit;
  text-decoration: none;
}

/* 原生 button_height_large = 56dp，主按钮 text_size_title；et_pass→bt_bind marginTop 20dp */
.bind-btn {
  height: 48px;
  margin-top: 20px;
  border-radius: 8px;
  font-size: 16px;
  font-weight: 600;
}

/* 原生 bt_bind 下方：tv_scan 左对齐（drawableStart + text_link），tv_demo 右对齐（text_secondary） */
.bind-actions {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-top: 12px;
}

.bind-scan,
.bind-demo {
  border: 0;
  background: transparent;
  font-size: 14px;
  padding: 4px 0;
}

.bind-scan {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--sc-primary);
}


.bind-demo {
  color: var(--muted);
}

.bind-scan:active,
.bind-demo:active {
  opacity: 0.7;
}

/* 底部：tv_install（帮助）居中 → DividerStyle → tv_version 居中；原生 marginBottom 10dp */
.bind-bottom {
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 12px 32px calc(10px + var(--inset-bottom));
}

.bind-help {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 14px;
  padding: 4px 0;
}

.bind-divider {
  width: 100%;
  height: 1px;
  margin: 12px 0;
  background: var(--border);
}

.bind-version {
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}

</style>
