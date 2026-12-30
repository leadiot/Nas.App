<!--
 * 移动端内置文档窗口：顶栏返回，内容用 iframe 展示本地协议页或远程页面。
 -->
<script setup>
import { ref, watch } from "vue";
import ScIcon from "@/components/ScIcon.vue";

const props = defineProps({
  title: { type: String, default: "" },
  src: { type: String, required: true },
});

defineEmits(["close"]);

const loading = ref(true);

watch(
  () => props.src,
  () => {
    loading.value = true;
  },
);
</script>

<template>
  <div class="doc-window sc-fill">
    <header class="doc-bar">
      <button
        type="button"
        class="doc-back"
        :aria-label="$t('common.action.back')"
        @click="$emit('close')"
      >
        <ScIcon name="arrow_back" />
      </button>
      <h1 class="doc-title">{{ title }}</h1>
    </header>

    <div class="doc-body">
      <iframe
        class="doc-frame"
        :src="src"
        :title="title"
        sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
        @load="loading = false"
      />
      <p v-if="loading" class="doc-loading">{{ $t("common.state.loading") }}</p>
    </div>
  </div>
</template>

<style scoped>
.doc-window {
  z-index: 70;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}

.doc-bar {
  display: flex;
  flex: none;
  align-items: center;
  height: calc(56px + var(--inset-top));
  padding: var(--inset-top) 16px 0;
  background: var(--sc-primary);
}

.doc-back {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  margin-left: -10px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-primary);
}

.doc-back svg {
  width: 22px;
  height: 22px;
}

.doc-back:active {
  background: color-mix(in srgb, var(--sc-on-primary) 16%, transparent);
}

.doc-title {
  flex: 1;
  min-width: 0;
  font-size: 20px;
  font-weight: 500;
  letter-spacing: 0.2px;
  color: var(--sc-on-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.doc-body {
  position: relative;
  flex: 1;
  min-height: 0;
  background: #ffffff;
}

.doc-frame {
  display: block;
  width: 100%;
  height: 100%;
  border: 0;
  background: #ffffff;
}

.doc-loading {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  left: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--muted);
  font-size: 13px;
  background: var(--panel);
}
</style>
