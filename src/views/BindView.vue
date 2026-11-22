<script setup>
import { computed, reactive, ref } from "vue";
import { bind, session } from "@/session";
import { t } from "@/i18n";

const form = reactive({
  host: session.info?.host ?? "",
  codes: "",
  pass: "",
});

const submitting = ref(false);
const error = ref("");

const canSubmit = computed(
  () => form.host.trim() !== "" && form.codes.trim() !== "" && form.pass !== "" && !submitting.value,
);

async function submit() {
  error.value = "";

  if (form.host.trim() === "") {
    error.value = t("bind.error.host");
    return;
  }
  if (form.codes.trim().length !== 12) {
    error.value = t("bind.error.codes");
    return;
  }
  if (form.pass.length !== 16) {
    error.value = t("bind.error.pass");
    return;
  }

  submitting.value = true;
  try {
    await bind({
      host: form.host.trim(),
      codes: form.codes.trim(),
      pass: form.pass,
    });
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    submitting.value = false;
  }
}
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
      </div>

      <div class="bind-form">
        <label class="bind-field">
          <span>{{ $t("bind.host") }}</span>
          <input
            v-model="form.host"
            class="input"
            :placeholder="$t('bind.hostPlaceholder')"
            autocomplete="off"
          />
        </label>

        <label class="bind-field">
          <span>{{ $t("bind.codes") }}</span>
          <input
            v-model="form.codes"
            class="input"
            maxlength="12"
            :placeholder="$t('bind.codesPlaceholder')"
            autocomplete="off"
          />
        </label>

        <label class="bind-field">
          <span>{{ $t("bind.pass") }}</span>
          <input
            v-model="form.pass"
            class="input"
            type="password"
            maxlength="16"
            :placeholder="$t('bind.passPlaceholder')"
            autocomplete="off"
            @keyup.enter="submit"
          />
        </label>

        <div v-if="error || session.error" class="bind-error">
          {{ error || session.error }}
        </div>

        <button type="button" class="btn primary bind-submit" :disabled="!canSubmit" @click="submit">
          {{ submitting ? $t("bind.submitting") : $t("bind.submit") }}
        </button>
      </div>

      <p class="bind-hint">{{ $t("bind.hint") }}</p>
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
  width: 380px;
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

.bind-submit {
  height: 36px;
  justify-content: center;
}

.bind-hint {
  margin-top: 16px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.5;
}
</style>
