/**
* 关于视图：应用名称、版本、运行平台等信息，以及官网 / 仓库 / 联系方式。
* 版本号支持连击 5 次切换调试模式（与移动端我的页一致，复用 @/debug）。
*/
<script setup>
import { computed, onMounted, ref } from "vue";
import ScCard from "@/components/ScCard.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPage from "@/components/ScPage.vue";
import { browserOpen, getAppInfo } from "@/api";
import { noteDebugTap } from "@/debug";
import { RELEASE_DATE } from "@/release";
import { t } from "@/i18n";
import { usePageToast, toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const SITE_URL = "http://www.c-nas.net";
const ATOMGIT_URL = "https://atomgit.com/leadiot/nas.app";
const GITEE_URL = "https://gitee.com/leadiot/nas.app";
const GITHUB_URL = "https://github.com/leadiot/nas.app";

// 相关链接：图标方块 + 标题 + 副标题 + 外链箭头的卡片网格
const linkItems = computed(() => [
  { tone: "site", icon: "globe", titleKey: "about.site", subtitle: SITE_URL, url: SITE_URL },
  { tone: "contact", icon: "chat", titleKey: "about.contact", subtitleKey: "about.qqGroup", url: "https://qm.qq.com/cgi-bin/qm/qr?k=&group_code=423358584" },
  { tone: "atomgit", icon: "atomgit", titleKey: "about.repoAtomGit", subtitle: ATOMGIT_URL, url: ATOMGIT_URL },
  { tone: "gitee", icon: "gitee", titleKey: "about.repoGitee", subtitle: GITEE_URL, url: GITEE_URL },
  { tone: "github", icon: "github", titleKey: "about.repoGithub", subtitle: GITHUB_URL, url: GITHUB_URL },
]);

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
  <ScPage :title="$t('about.title')" :description="$t('about.description')">
    <div class="about">
      <!-- 应用信息 -->
      <ScCard>
        <h3 class="about-card-title">{{ $t("about.infoTitle") }}</h3>
        <dl class="about-grid">
          <div class="about-cell">
            <dt>{{ $t("about.version") }}</dt>
            <dd @click="onVersionTap">
              {{ versionText }}
            </dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.releaseDate") }}</dt>
            <dd>{{ RELEASE_DATE || "—" }}</dd>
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
      </ScCard>

      <ScCard>
        <h3 class="about-card-title">{{ $t("about.introTitle") }}</h3>
        <p class="about-intro">{{ $t("about.intro") }}</p>
      </ScCard>

      <!-- 相关链接 -->
      <ScCard>
        <h3 class="about-card-title">{{ $t("about.linksTitle") }}</h3>
        <div class="about-links-grid">
          <button
            v-for="item in linkItems"
            :key="item.titleKey"
            type="button"
            class="link-card"
            :class="`tone-${item.tone}`"
            :disabled="!item.url"
            @click="item.url && open(item.url)"
          >
            <span class="link-card-icon"><ScIcon :name="item.icon" /></span>
            <span class="link-card-body">
              <span class="link-card-title">{{ $t(item.titleKey) }}</span>
              <span class="link-card-sub">{{ item.subtitle || $t(item.subtitleKey) }}</span>
            </span>
            <ScIcon v-if="item.url" name="external" :size="16" color="var(--muted)" />
          </button>
        </div>
      </ScCard>
    </div>
  </ScPage>
</template>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 760px;
  color: var(--text-soft);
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

.about-links-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.link-card {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 12px 14px;
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--panel);
  text-align: left;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.link-card:hover:not(:disabled) {
  border-color: var(--brand);
  background: var(--hover);
}

.link-card:disabled {
  cursor: default;
}

.link-card-icon {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  border-radius: 9px;
  color: #fff;
}

.link-card-icon svg {
  width: 20px;
  height: 20px;
}

.tone-site .link-card-icon {
  background: var(--brand);
}

.tone-atomgit .link-card-icon {
  background: #d81e06;
}

.tone-gitee .link-card-icon {
  background: var(--sc-brand-gitee);
}

.tone-github .link-card-icon {
  background: var(--sc-brand-github);
}

.tone-contact .link-card-icon {
  background: var(--accent);
}

.link-card-body {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.link-card-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text);
}

.link-card-sub {
  font-size: 12px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}


@media (max-width: 640px) {
  .about-grid,
  .about-links-grid {
    grid-template-columns: 1fr;
  }
}
</style>
