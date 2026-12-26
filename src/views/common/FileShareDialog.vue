/**
 * 创建文件分享弹窗（桌面 / 移动共用）。
 * 表单态填写可访问次数、有效期限与选填分享说明，提交成功后切到结果态展示服务端生成的链接。
 */
<script setup>
import { ref, watch } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScInput from "@/components/ScInput.vue";
import {
  copyShareLink,
  createShare,
  EXPIRE_PRESETS,
  expiryFromPreset,
  openShareLink,
} from "@/composables/useFileShare";
import { toastSuccess } from "@/composables/useToast";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";

const open = defineModel("open", { type: Boolean, default: false });

const props = defineProps({
  file: { type: Object, default: null },
});

const emit = defineEmits(["created"]);

const step = ref("form");
const maxUsesText = ref("");
const preset = ref("day7");
const customDate = ref("");
const note = ref("");
const busy = ref(false);
const error = ref("");
const result = ref(null);

const presetItems = EXPIRE_PRESETS.map((item) => ({ value: item.key, labelKey: item.labelKey }));

watch(open, (value) => {
  if (value) {
    step.value = "form";
    maxUsesText.value = "";
    preset.value = "day7";
    customDate.value = "";
    note.value = "";
    error.value = "";
    result.value = null;
  }
});

function requestClose() {
  if (busy.value) return;
  open.value = false;
}

async function submit() {
  if (!props.file?.id || busy.value) return;
  error.value = "";

  const raw = maxUsesText.value.trim();
  const maxUses = raw === "" ? 0 : Number(raw);
  if (!Number.isInteger(maxUses) || maxUses < 0 || maxUses > 999999) {
    error.value = t("share.error.invalidUses");
    return;
  }

  let expireTime = 0;
  if (preset.value === "custom") {
    expireTime = customDate.value ? new Date(customDate.value).getTime() : 0;
    if (expireTime <= Date.now()) {
      error.value = t("share.error.invalidExpire");
      return;
    }
  } else {
    expireTime = expiryFromPreset(preset.value);
  }

  const shareNote = note.value.trim();
  if (shareNote.length > 200) {
    error.value = t("share.error.invalidNote");
    return;
  }

  busy.value = true;
  try {
    result.value = await createShare(props.file.id, maxUses, expireTime, shareNote);
    step.value = "result";
    emit("created", result.value);
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
  }
}

async function copyLink() {
  if (!result.value?.url) return;
  await copyShareLink(result.value.url);
  toastSuccess(t("share.hint.copySuccess"));
}

function openLink() {
  openShareLink(result.value?.url);
}
</script>

<template>
  <ScDialog :open="open" :title="step === 'form' ? $t('share.title') : $t('share.hint.created')"
    @close="requestClose">
    <div v-if="step === 'form'" class="share-form">
      <p class="share-file" :title="file?.name">{{ file?.name || "" }}</p>

      <label class="share-field">
        <span>{{ $t("share.field.maxUses") }}</span>
        <ScInput v-model="maxUsesText" type="number" min="0" max="999999" step="1"
          :placeholder="$t('share.field.maxUsesPlaceholder')" />
      </label>
      <p class="share-hint">{{ $t("share.hint.countRule") }}</p>

      <label class="share-field">
        <span>{{ $t("share.field.expire") }}</span>
        <ScSelect v-model="preset" :items="presetItems" :aria-label="$t('share.field.expire')" />
      </label>

      <label v-if="preset === 'custom'" class="share-field">
        <span>{{ $t("share.field.customExpire") }}</span>
        <input v-model="customDate" class="input" type="datetime-local" />
      </label>

      <label class="share-field">
        <span>{{ $t("share.field.note") }}</span>
        <ScInput v-model="note" maxlength="200" :placeholder="$t('share.field.notePlaceholder')" />
      </label>
      <p class="share-hint">{{ $t("share.hint.noteRule") }}</p>

      <p class="share-hint share-lan">{{ $t("share.hint.lanOnly") }}</p>
      <p v-if="error" class="share-error">{{ error }}</p>
    </div>

    <div v-else class="share-result">
      <input :value="result?.url || ''" class="input share-url" type="text" readonly
        @focus="$event.target.select()" />
      <p class="share-hint share-lan">{{ $t("share.hint.lanOnly") }}</p>
      <p class="share-hint">{{ $t("share.hint.countRule") }}</p>
    </div>

    <template #actions>
      <template v-if="step === 'form'">
        <ScButton :disabled="busy" @click="requestClose">{{ $t("common.action.cancel") }}</ScButton>
        <ScButton type="primary" :loading="busy" :aria-busy="busy" @click="submit">
          {{ $t("share.action.create") }}
        </ScButton>
      </template>
      <template v-else>
        <ScButton @click="copyLink">{{ $t("share.action.copy") }}</ScButton>
        <ScButton @click="openLink">{{ $t("share.action.open") }}</ScButton>
        <ScButton type="primary" @click="requestClose">{{ $t("common.action.close") }}</ScButton>
      </template>
    </template>
  </ScDialog>
</template>

<style scoped>
.share-form,
.share-result {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.share-file {
  margin: 0 0 4px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.share-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 13px;
}

.share-field .sc-select {
  width: 100%;
}

.share-hint {
  margin: 0;
  font-size: 12px;
  color: var(--sc-text-secondary, var(--sc-muted, #86909c));
  line-height: 1.5;
}

.share-lan {
  color: var(--sc-primary, #165dff);
}

.share-error {
  margin: 0;
  font-size: 12px;
  color: var(--sc-error, #f53f3f);
}

.share-url {
  width: 100%;
}
</style>
