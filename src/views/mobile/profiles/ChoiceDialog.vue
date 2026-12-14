<!--
 * 我的 → 外观 / 主题色 / 界面语言共用的单选弹窗。
 * 选项由调用方预先算好 label，本组件只负责展示与回调，点击当前项也交给调用方决定。
 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";

defineProps({
  title: { type: String, required: true },
  options: { type: Array, default: () => [] },
  value: { type: String, default: "" },
});

const emit = defineEmits(["close", "select"]);
</script>

<template>
  <div class="dialog-mask" @click.self="emit('close')">
    <div class="dialog" role="dialog" :aria-label="title">
      <h3 class="dialog-title">{{ title }}</h3>
      <div class="choice-options">
        <button
          v-for="option in options"
          :key="option.value"
          type="button"
          class="choice-option"
          :class="{ active: value === option.value }"
          @click="emit('select', option.value)"
        >
          <span>{{ option.label }}</span>
          <ScIcon v-if="value === option.value" class="choice-check" name="check" />
        </button>
      </div>
      <div class="dialog-actions">
        <ScButton @click="emit('close')">
          {{ $t("common.cancel") }}
        </ScButton>
      </div>
    </div>
  </div>
</template>

<style scoped>
.choice-options {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.choice-option {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  height: 44px;
  padding: 0 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel);
  color: var(--text);
  font-size: 14px;
  text-align: left;
}

.choice-option.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}

.choice-check {
  flex: none;
  width: 18px;
  height: 18px;
}
</style>
