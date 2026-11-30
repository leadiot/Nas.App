<!--
 * 隐私政策同意弹窗，对应 Nas.Android PrivacyConsentHelper + dialog_privacy_consent.xml。
 * 规格：标题 18sp 粗体 → ScrollView 正文 14sp 最大 220dp → 底部右对齐两按钮。
 * setCancelable(false) 等价：无遮罩点击关闭、无 ESC 关闭。
 * 点击《服务协议》/《隐私政策》打开打包好的 html。
 -->
<script setup>
import { computed } from "vue";
import { browserOpen } from "@/api";
import { t } from "@/i18n";

const TERMS_URL = "http://www.c-nas.net/terms.html";
const PRIVACY_URL = "http://www.c-nas.net/privacy.html";

const emit = defineEmits(["agree", "disagree"]);

function escapeHtml(text) {
  return String(text ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

const messageHtml = computed(() => {
  const text = t("privacy.consent");
  const termsLabel = t("privacy.termsLabel");
  const privacyLabel = t("privacy.privacyLabel");
  let html = escapeHtml(text).replace(/\n/g, "<br/>");
  html = html.split(termsLabel).join(`<a class="privacy-link" data-url="${TERMS_URL}">${escapeHtml(termsLabel)}</a>`);
  html = html.split(privacyLabel).join(`<a class="privacy-link" data-url="${PRIVACY_URL}">${escapeHtml(privacyLabel)}</a>`);
  return html;
});

function onBodyClick(event) {
  const anchor = event.target?.closest("a.privacy-link");
  if (!anchor) return;
  event.preventDefault();
  const url = anchor.dataset.url;
  if (url) browserOpen(url).catch(() => window.open(url, "_blank"));
}
</script>

<template>
  <div class="privacy-mask">
    <div class="privacy-dialog">
      <h3 class="privacy-title">{{ $t("privacy.title") }}</h3>

      <div class="privacy-scroll" @click="onBodyClick">
        <p class="privacy-text" v-html="messageHtml"></p>
      </div>

      <div class="privacy-actions">
        <button type="button" class="privacy-btn-secondary" @click="emit('disagree')">
          {{ $t("privacy.disagree") }}
        </button>
        <button type="button" class="privacy-btn-primary" @click="emit('agree')">
          {{ $t("privacy.agree") }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 原生 AlertDialog + dialog_privacy_consent.xml */
.privacy-mask {
  position: fixed;
  inset: 0;
  z-index: 2000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.45);
}

.privacy-dialog {
  width: min(100%, 420px);
  max-height: 60vh; /* 原生 maxHeight = screenHeight * 0.6 */
  display: flex;
  flex-direction: column;
  padding: 20px; /* 原生 padding 20dp */
  border-radius: 12px;
  background: var(--panel);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.2);
}

/* 原生 tv_title：18sp 粗体 text_primary */
.privacy-title {
  margin: 0;
  color: var(--text);
  font-size: 18px;
  font-weight: 700;
}

/* 原生 ScrollView：maxHeight 220dp */
.privacy-scroll {
  flex: 1;
  min-height: 0;
  margin-top: 12px;
  padding-right: 2px;
  overflow-y: auto;
}

/* 原生 tv_message：14sp，lineSpacingExtra 4dp */
.privacy-text {
  margin: 0;
  color: var(--text);
  font-size: 14px;
  line-height: 1.7;
  white-space: normal;
}

.privacy-text :deep(ul),
.privacy-text :deep(ol),
.privacy-text :deep(li) {
  margin: 0;
  padding: 0;
}

.privacy-link {
  color: var(--brand);
  text-decoration: none;
  cursor: pointer;
}

.privacy-link:hover {
  text-decoration: underline;
}

/* 原生底部 LinearLayout: gravity end, 按钮间距 8dp */
.privacy-actions {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  gap: 8px;
  margin-top: 16px;
  padding-top: 4px;
}

/* 原生 btn_disagree: Widget.MaterialComponents.Button.TextButton，text_secondary，16sp */
.privacy-btn-secondary {
  border: 0;
  background: transparent;
  color: var(--text-soft);
  font-size: 16px;
  padding: 8px 16px;
  min-height: 36px;
}

/* 原生 btn_agree: Widget.MaterialComponents.Button（主色），16sp */
.privacy-btn-primary {
  border: 0;
  border-radius: 8px;
  background: var(--brand);
  color: #fff;
  font-size: 16px;
  font-weight: 500;
  padding: 8px 20px;
  min-height: 40px;
}

.privacy-btn-primary:active {
  filter: brightness(0.9);
}
</style>
