/**
* 关于视图：应用名称、版本、运行平台等信息，以及官网 / 仓库 / 联系方式。
* 版本号支持连击 5 次切换调试模式（与移动端我的页一致，复用 @/debug）。
*/
<script setup>
import { computed, onMounted, ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { browserOpen, getAppInfo } from "@/api";
import { noteDebugTap } from "@/debug";
import { t } from "@/i18n";
import { usePageToast, toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const SITE_URL = "http://www.c-nas.net";
const REPO_URL = "https://gitee.com/leadiot/nas.net";

const info = ref(null);
const error = ref("");
const notice = ref("");
usePageToast({ error, notice });

const versionText = computed(() => (info.value?.version ? `v${info.value.version}` : "—"));

// os / arch 来自 std::env::consts，首字母大写后拼接，例如 "Windows · x86_64"
const platformText = computed(() => {
  const item = info.value;
  if (!item) {
    return "";
  }
  const os = String(item.os || "");
  const arch = String(item.arch || "");
  const osLabel = os ? os.charAt(0).toUpperCase() + os.slice(1) : "";
  return [osLabel, arch].filter(Boolean).join(" · ");
});

onMounted(loadInfo);

async function loadInfo() {
  try {
    info.value = await getAppInfo();
  } catch (e) {
    error.value = errorText(e);
  }
}

async function open(url) {
  error.value = "";
  try {
    await browserOpen(url);
  } catch (e) {
    error.value = errorText(e);
  }
}

async function copy(text) {
  error.value = "";
  try {
    await navigator.clipboard.writeText(text);
    notice.value = t("about.copied");
  } catch (e) {
    error.value = errorText(e);
  }
}

// 版本号连点 5 次切换调试模式：开启后后端日志级别变为 DEBUG
async function onVersionTap() {
  try {
    const enabled = await noteDebugTap();
    if (enabled === null) {
      return;
    }
    notice.value = t(enabled ? "mine.debugOn" : "mine.debugOff");
  } catch (e) {
    toastError(errorText(e));
  }
}
</script>

<template>
  <PageShell :title="$t('about.title')" :description="$t('about.description')">
    <div class="about">
      <!-- 应用信息 -->
      <section class="about-card">
        <h3 class="about-card-title">{{ $t("about.infoTitle") }}</h3>
        <dl class="about-grid">
          <div class="about-cell">
            <dt>{{ $t("about.version") }}</dt>
            <dd>
              <button type="button" class="about-version-link" :title="$t('about.versionHint')" @click="onVersionTap">
                {{ versionText }}
              </button>
            </dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.platform") }}</dt>
            <dd>{{ platformText || "—" }}</dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.platform") }}</dt>
            <dd>{{ platformText || "—" }}</dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.tauri") }}</dt>
            <dd>{{ info?.tauriVersion || "—" }}</dd>
          </div>
          <div class="about-cell about-cell-wide">
            <dt>{{ $t("about.dataDir") }}</dt>
            <dd class="about-cell-path">
              <span class="about-path">{{ info?.dataDir || "—" }}</span>
              <button v-if="info?.dataDir" type="button" class="link-btn" @click="copy(info.dataDir)">
                {{ $t("about.copy") }}
              </button>
            </dd>
          </div>
        </dl>
      </section>

      <section class="about-card">
        <h3 class="about-card-title">{{ $t("about.infoTitle") }}</h3>
        <p class="about-intro">{{ $t("about.intro") }}</p>
      </section>

      <!-- 相关链接 -->
      <section class="about-card">
        <h3 class="about-card-title">{{ $t("about.linksTitle") }}</h3>
        <dl class="about-links">
          <div class="about-link-row">
            <dt>{{ $t("about.site") }}</dt>
            <dd>
              <button type="button" class="link-btn" @click="open(SITE_URL)">{{ SITE_URL }}</button>
            </dd>
          </div>
          <div class="about-link-row">
            <dt>{{ $t("about.repo") }}</dt>
            <dd>
              <button type="button" class="link-btn" @click="open(REPO_URL)">{{ REPO_URL }}</button>
            </dd>
          </div>
          <div class="about-link-row">
            <dt>{{ $t("about.contact") }}</dt>
            <dd class="about-plain">{{ $t("about.qqGroup") }}</dd>
          </div>
        </dl>
      </section>
    </div>
  </PageShell>
</template>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 760px;
  color: var(--text-soft);
}

.about-version-link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text);
  font-size: 13px;
  font: inherit;
  cursor: pointer;
}

.about-version-link:hover {
  color: var(--brand);
  text-decoration: underline;
}

.about-card {
  padding: 14px 18px;
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--panel);
}

.about-card-title {
  margin: 0 0 12px;
  font-size: 13px;
  font-weight: 600;
  color: var(--muted);
}

.about-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 18px;
  margin: 0;
}

.about-cell {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.about-cell-wide {
  grid-column: 1 / -1;
}

.about-cell dt {
  font-size: 12px;
  color: var(--muted);
}

.about-cell dd {
  margin: 0;
  font-size: 13px;
  color: var(--text);
  word-break: break-all;
}

.about-cell-path {
  display: flex;
  align-items: center;
  gap: 8px;
}

.about-path {
  min-width: 0;
  word-break: break-all;
}

.about-intro {
  margin: 0;
  white-space: pre-line;
  line-height: 1.7;
  font-size: 13px;
}

.about-links {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
}

.about-link-row {
  display: flex;
  gap: 10px;
  font-size: 13px;
}

.about-link-row dt {
  flex: none;
  width: 72px;
  color: var(--muted);
}

.about-link-row dd {
  margin: 0;
  min-width: 0;
  word-break: break-all;
}

.about-plain {
  color: var(--text);
}

@media (max-width: 640px) {
  .about-grid {
    grid-template-columns: 1fr;
  }
}
</style>
