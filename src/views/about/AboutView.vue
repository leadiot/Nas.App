/**
* 关于视图
*/
<script setup>
import { ref } from "vue";
import PageShell from "@/components/PageShell.vue";
import { browserOpen } from "@/api";
import { errorText } from "@/utils/format";

const SITE_URL = "http://www.c-scm.net";
const REPO_URL = "https://gitee.com/leadiot/nas.net";

const error = ref("");

async function open(url) {
  error.value = "";
  try {
    await browserOpen(url);
  } catch (e) {
    error.value = errorText(e);
  }
}
</script>

<template>
  <PageShell :title="$t('about.title')" :description="$t('about.description')">
    <div class="about">
      <p class="about-stack">{{ $t("about.stack") }}</p>
      <p class="about-intro">{{ $t("about.intro") }}</p>

      <dl class="about-links">
        <div class="about-row">
          <dt>{{ $t("about.site") }}</dt>
          <dd>
            <button type="button" class="link-btn" @click="open(SITE_URL)">{{ SITE_URL }}</button>
          </dd>
        </div>
        <div class="about-row">
          <dt>{{ $t("about.repo") }}</dt>
          <dd>
            <button type="button" class="link-btn" @click="open(REPO_URL)">{{ REPO_URL }}</button>
          </dd>
        </div>
        <div class="about-row">
          <dt>{{ $t("about.contact") }}</dt>
          <dd class="about-plain">{{ $t("about.qqGroup") }}</dd>
        </div>
      </dl>

      <p v-if="error" class="notice">{{ error }}</p>
    </div>
  </PageShell>
</template>

<style scoped>
.about {
  display: flex;
  flex-direction: column;
  gap: 10px;
  max-width: 720px;
  color: var(--text-soft);
}

.about-stack {
  font-size: 12px;
  color: var(--muted);
}

.about-intro {
  white-space: pre-line;
  line-height: 1.7;
  font-size: 13px;
}

.about-links {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin: 0;
  font-size: 13px;
}

.about-row {
  display: flex;
  gap: 10px;
}

.about-row dt {
  flex: none;
  width: 72px;
  color: var(--muted);
}

.about-row dd {
  margin: 0;
  min-width: 0;
  word-break: break-all;
}
</style>
