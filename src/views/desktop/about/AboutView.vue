/**
* 关于视图：应用名称、版本、运行平台等信息，以及官网 / 仓库 / 联系方式。
* 版本号支持连击 5 次切换调试模式（与移动端我的页一致，复用 @/debug）。
*/
<script setup>
import { computed, onMounted, reactive, ref } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScCard from "@/components/ScCard.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInput from "@/components/ScInput.vue";
import ScPage from "@/components/ScPage.vue";
import ScSegmented from "@/components/ScSegmented.vue";
import { browserOpen, getAppInfo } from "@/api";
import { noteDebugTap } from "@/debug";
import { RELEASE_DATE } from "@/release";
import { t } from "@/i18n";
import { usePageToast, toastError } from "@/composables/useToast";
import { errorText } from "@/utils/format";

const SITE_URL = "http://www.c-nas.net";
const ATOMGIT_URL = "https://atomgit.com/leadiot/nas.app";
const ISSUES_URL = "https://atomgit.com/LeadIOT/Nas.App/issues";
const NEW_ISSUE_URL = `${ISSUES_URL}/new`;
const GITEE_URL = "https://gitee.com/leadiot/nas.app";
const GITHUB_URL = "https://github.com/leadiot/nas.app";

// 相关链接：图标方块 + 标题 + 副标题 + 外链箭头的卡片网格
const linkItems = computed(() => [
  { tone: "site", icon: "globe", titleKey: "about.link.site", subtitle: SITE_URL, url: SITE_URL },
  { tone: "contact", icon: "chat", titleKey: "about.info.contact", subtitleKey: "about.info.qqGroup", url: "https://qm.qq.com/cgi-bin/qm/qr?k=&group_code=423358584" },
  { tone: "issue", icon: "bug_report", titleKey: "about.issue.entry", subtitleKey: "about.issue.subtitle", action: "issue" },
  { tone: "atomgit", icon: "atomgit", titleKey: "about.link.repoAtomGit", subtitle: ATOMGIT_URL, url: ATOMGIT_URL },
  { tone: "gitee", icon: "gitee", titleKey: "about.link.repoGitee", subtitle: GITEE_URL, url: GITEE_URL },
  { tone: "github", icon: "github", titleKey: "about.link.repoGithub", subtitle: GITHUB_URL, url: GITHUB_URL },
]);

const ISSUE_TYPES = [
  { key: "bug", labelKey: "about.issue.typeBug" },
  { key: "feature", labelKey: "about.issue.typeFeature" },
  { key: "other", labelKey: "common.option.other" },
];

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

// Issue 提交表单：正文模板会带上客户端自动采集的环境信息，避免用户手工抄写。
const issueOpen = ref(false);
const issueForm = reactive({ type: "bug", title: "", details: "" });

const issueTypeLabel = computed(() => {
  const item = ISSUE_TYPES.find((entry) => entry.key === issueForm.type);
  return item ? t(item.labelKey) : "";
});

const issueBody = computed(() =>
  t("about.issue.report", {
    type: issueTypeLabel.value,
    details: issueForm.details.trim() || "—",
    version: versionText.value,
    date: RELEASE_DATE || "—",
    platform: platformText.value || "—",
    tauri: info.value?.tauriVersion || "—",
  }),
);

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
    notice.value = t("common.state.copied");
  } catch (e) {
    error.value = errorText(e);
  }
}

function onLinkClick(item) {
  if (item.action === "issue") {
    error.value = "";
    issueOpen.value = true;
    return;
  }
  if (item.url) {
    open(item.url);
  }
}

async function copyIssueBody() {
  await copy(issueBody.value);
  if (!error.value) {
    notice.value = t("about.issue.copied");
  }
}

async function submitIssue() {
  error.value = "";
  const title = issueForm.title.trim();
  if (!title) {
    error.value = t("about.issue.titleRequired");
    return;
  }
  if (!issueForm.details.trim()) {
    error.value = t("about.issue.detailsRequired");
    return;
  }

  const url = `${NEW_ISSUE_URL}?title=${encodeURIComponent(title)}&body=${encodeURIComponent(issueBody.value)}`;
  try {
    await browserOpen(url);
    issueOpen.value = false;
    notice.value = t("about.issue.opened");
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
    notice.value = t(enabled ? "mine.debug.on" : "mine.debug.off");
  } catch (e) {
    toastError(errorText(e));
  }
}
</script>

<template>
  <ScPage :title="$t('menu.system.about')" :description="$t('about.base.description')">
    <div class="about">
      <!-- 应用信息 -->
      <ScCard>
        <h3 class="about-card-title">{{ $t("about.info.title") }}</h3>
        <dl class="about-grid">
          <div class="about-cell">
            <dt>{{ $t("about.info.version") }}</dt>
            <dd @click="onVersionTap">
              {{ versionText }}
            </dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.info.releaseDate") }}</dt>
            <dd>{{ RELEASE_DATE || "—" }}</dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.info.platform") }}</dt>
            <dd>{{ platformText || "—" }}</dd>
          </div>
          <div class="about-cell">
            <dt>{{ $t("about.info.tauri") }}</dt>
            <dd>{{ info?.tauriVersion || "—" }}</dd>
          </div>
          <div class="about-cell about-cell-wide">
            <dt>{{ $t("about.info.dataDir") }}</dt>
            <dd class="about-cell-path">
              <span class="about-path">{{ info?.dataDir || "—" }}</span>
              <button v-if="info?.dataDir" type="button" class="link-btn" @click="copy(info.dataDir)">
                {{ $t("common.action.copy") }}
              </button>
            </dd>
          </div>
        </dl>
      </ScCard>

      <ScCard>
        <h3 class="about-card-title">{{ $t("about.info.introTitle") }}</h3>
        <p class="about-intro">{{ $t("about.base.intro") }}</p>
      </ScCard>

      <!-- 相关链接 -->
      <ScCard>
        <h3 class="about-card-title">{{ $t("about.link.title") }}</h3>
        <div class="about-links-grid">
          <button
            v-for="item in linkItems"
            :key="item.titleKey"
            type="button"
            class="link-card"
            :class="`tone-${item.tone}`"
            :disabled="!item.url && !item.action"
            @click="onLinkClick(item)"
          >
            <span class="link-card-icon"><ScIcon :name="item.icon" /></span>
            <span class="link-card-body">
              <span class="link-card-title">{{ $t(item.titleKey) }}</span>
              <span class="link-card-sub">{{ item.subtitle || $t(item.subtitleKey) }}</span>
            </span>
            <ScIcon v-if="item.url" name="open_in_new" :size="16" color="var(--muted)" />
          </button>
        </div>
      </ScCard>
    </div>

    <!-- Issue 提交：在客户端整理好标题与报告正文，再由浏览器打开 AtomGit 新建页 -->
    <ScDialog v-model:open="issueOpen" :title="$t('about.issue.entry')" width="620px">
      <div class="issue-form">
        <p class="issue-hint">{{ $t("about.issue.hint") }}</p>
        <label class="issue-field">
          <span>{{ $t("about.issue.type") }}</span>
          <ScSegmented
            v-model="issueForm.type"
            :items="ISSUE_TYPES"
            :aria-label="$t('about.issue.type')"
          />
        </label>
        <label class="issue-field">
          <span>{{ $t("about.issue.title") }}</span>
          <ScInput
            v-model="issueForm.title"
            :placeholder="$t('about.issue.titlePlaceholder')"
            maxlength="100"
            clearable
          />
        </label>
        <label class="issue-field">
          <span>{{ $t("about.issue.details") }}</span>
          <textarea
            v-model="issueForm.details"
            class="input issue-textarea"
            rows="7"
            :placeholder="$t('about.issue.detailsPlaceholder')"
          ></textarea>
        </label>
        <div class="issue-field">
          <span>{{ $t("about.issue.preview") }}</span>
          <pre class="issue-preview">{{ issueBody }}</pre>
        </div>
        <p class="issue-login-hint">
          {{ $t("about.issue.loginHint") }}
          <button type="button" class="link-btn" @click="open(ISSUES_URL)">
            {{ $t("about.issue.list") }}
          </button>
        </p>
      </div>
      <template #actions>
        <ScButton variant="text" @click="issueOpen = false">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton variant="plain" @click="copyIssueBody">{{ $t("about.issue.copy") }}</ScButton>
        <ScButton type="primary" @click="submitIssue">{{ $t("about.issue.open") }}</ScButton>
      </template>
    </ScDialog>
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
  border-color: var(--sc-primary);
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
  color: var(--sc-on-primary);
}

.link-card-icon svg {
  width: 20px;
  height: 20px;
}

.tone-site .link-card-icon {
  background: var(--sc-primary);
}

.tone-atomgit .link-card-icon {
  background: var(--sc-brand-atomgit);
}

.tone-gitee .link-card-icon {
  background: var(--sc-brand-gitee);
}

.tone-github .link-card-icon {
  background: var(--sc-brand-github);
}

.tone-contact .link-card-icon {
  background: var(--sc-primary);
}

.tone-issue .link-card-icon {
  background: var(--sc-error);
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

.issue-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.issue-hint,
.issue-login-hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted);
}

.issue-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.issue-textarea {
  width: 100%;
  height: auto;
  padding: 8px 10px;
  resize: vertical;
}

.issue-preview {
  max-height: 180px;
  margin: 0;
  padding: 10px 12px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  color: var(--text-soft);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}

@media (max-width: 640px) {
  .about-grid,
  .about-links-grid {
    grid-template-columns: 1fr;
  }
}
</style>
