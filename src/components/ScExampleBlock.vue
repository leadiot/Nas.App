<!--
 * ScExampleBlock —— 组件示例的通用展示块。
 * 每个 Sc 组件的独立示例文件用它承载：说明 + 实时演示 + 使用代码（可复制）+ Props 表。
 * 统一 sc- 前缀样式与 sc-* 令牌，桌面与移动共用，仅做窄屏自适应。
-->
<script setup>
import { ref } from "vue";
import ScIcon from "./ScIcon.vue";

const props = defineProps({
  /** 组件名，作为示例块标题（如 ScButton）。 */
  title: { type: String, required: true },
  /** 一句话说明组件职责。 */
  description: { type: String, default: "" },
  /** 使用代码片段（纯文本，复制按钮复制此内容）。 */
  code: { type: String, default: "" },
  /** Props 元数据数组：{ name, type, default, desc }。 */
  propsInfo: { type: Array, default: () => [] },
});

const copied = ref(false);
let copiedTimer = null;

function fallbackCopy(text) {
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  ta.select();
  try {
    document.execCommand("copy");
  } finally {
    document.body.removeChild(ta);
  }
}

async function copyCode() {
  if (!props.code) return;
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(props.code);
    } else {
      fallbackCopy(props.code);
    }
  } catch {
    fallbackCopy(props.code);
  }
  copied.value = true;
  clearTimeout(copiedTimer);
  copiedTimer = setTimeout(() => {
    copied.value = false;
  }, 1500);
}
</script>

<template>
  <article class="sc-example">
    <header class="sc-example__head">
      <h2 class="sc-example__title">{{ title }}</h2>
      <p v-if="description" class="sc-example__desc">{{ description }}</p>
    </header>

    <!-- 实时演示 -->
    <section class="sc-example__section">
      <h3 class="sc-example__label">{{ $t("scdemo.base.demo") }}</h3>
      <div class="sc-example__stage">
        <slot />
      </div>
    </section>

    <!-- 使用代码 -->
    <section v-if="code" class="sc-example__section">
      <h3 class="sc-example__label">
        {{ $t("scdemo.base.usage") }}
        <button type="button" class="sc-example__copy" @click="copyCode">
          <ScIcon :name="copied ? 'check' : 'draft'" />
          {{ copied ? $t("common.state.copied") : $t("scdemo.base.copy") }}
        </button>
      </h3>
      <pre class="sc-example__code"><code>{{ code }}</code></pre>
    </section>

    <!-- Props 表 -->
    <section v-if="propsInfo.length" class="sc-example__section">
      <h3 class="sc-example__label">{{ $t("scdemo.props.props") }}</h3>
      <div class="sc-example__table-wrap">
        <table class="sc-example__table">
          <thead>
            <tr>
              <th>{{ $t("scdemo.props.name") }}</th>
              <th>{{ $t("common.field.type") }}</th>
              <th>{{ $t("scdemo.props.default") }}</th>
              <th>{{ $t("scdemo.props.desc") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in propsInfo" :key="row.name">
              <td><code>{{ row.name }}</code></td>
              <td>{{ row.type }}</td>
              <td>{{ row.default ?? "—" }}</td>
              <td>{{ row.desc }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </article>
</template>

<style scoped>
.sc-example {
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-lg);
  background: var(--sc-surface);
  padding: var(--sc-space-5);
  margin-bottom: var(--sc-space-6);
}
.sc-example__head {
  margin-bottom: var(--sc-space-4);
}
.sc-example__title {
  margin: 0 0 4px;
  font-size: var(--sc-font-xl);
  font-weight: 700;
  color: var(--sc-on-surface);
}
.sc-example__desc {
  margin: 0;
  font-size: var(--sc-font-sm);
  color: var(--sc-on-surface-variant);
  line-height: 1.6;
}
.sc-example__section {
  margin-top: var(--sc-space-5);
}
.sc-example__label {
  display: flex;
  align-items: center;
  gap: var(--sc-space-2);
  margin: 0 0 var(--sc-space-2);
  font-size: var(--sc-font-sm);
  font-weight: 600;
  color: var(--sc-on-surface-variant);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.sc-example__stage {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--sc-space-3);
  padding: var(--sc-space-4);
  border: 1px dashed var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-background);
}
.sc-example__copy {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 10px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-pill);
  background: var(--sc-surface);
  color: var(--sc-primary);
  font-size: var(--sc-font-xs);
  font-weight: 500;
  text-transform: none;
  letter-spacing: 0;
  cursor: pointer;
}
.sc-example__copy:hover {
  background: var(--sc-primary-soft);
}
.sc-example__copy svg {
  width: 14px;
  height: 14px;
}
.sc-example__code {
  margin: 0;
  padding: var(--sc-space-4);
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: var(--sc-font-sm);
  line-height: 1.6;
  overflow-x: auto;
  white-space: pre;
}
.sc-example__table-wrap {
  overflow-x: auto;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-md);
}
.sc-example__table {
  width: 100%;
  border-collapse: collapse;
  font-size: var(--sc-font-sm);
}
.sc-example__table th,
.sc-example__table td {
  padding: 8px 12px;
  text-align: left;
  border-bottom: 1px solid var(--sc-outline);
  vertical-align: top;
}
.sc-example__table th {
  background: var(--sc-surface-variant);
  color: var(--sc-on-surface-variant);
  font-weight: 600;
  white-space: nowrap;
}
.sc-example__table tr:last-child td {
  border-bottom: 0;
}
.sc-example__table code {
  color: var(--sc-primary);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
</style>
