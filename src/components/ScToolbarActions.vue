<!--
 * ScToolbarActions —— 桌面列表页单行工具栏动作组
 * primaryKeys 中的动作常驻为 ScButton，其余收进 ScPopupMenu「更多」菜单；
 * 动作仅以 key 标识，文案全部走 labelKey 由运行时按语言渲染。
-->
<script setup>
import { computed } from "vue";
import ScButton from "@/components/ScButton.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";

const props = defineProps({
  /** [{ key, labelKey, icon?, type?, disabled?, danger? }] */
  actions: { type: Array, default: () => [] },
  /** 常驻显示的动作 key 列表；其余进入「更多」 */
  primaryKeys: { type: Array, default: () => [] },
});
const emit = defineEmits(["select"]);

const primary = computed(() =>
  props.actions.filter((action) => props.primaryKeys.includes(action.key))
);
const overflow = computed(() =>
  props.actions.filter((action) => !props.primaryKeys.includes(action.key))
);
const overflowItems = computed(() =>
  overflow.value.map((action) => ({
    key: action.key,
    labelKey: action.labelKey,
    disabled: !!action.disabled,
    danger: !!action.danger || action.type === "danger",
  }))
);
</script>

<template>
  <div class="sc-toolbar-actions">
    <ScButton
      v-for="action in primary"
      :key="action.key"
      :type="action.type || 'default'"
      :disabled="action.disabled"
      @click="emit('select', action.key)"
    >
      <ScIcon v-if="action.icon" :name="action.icon" />
      {{ $t(action.labelKey) }}
    </ScButton>
    <ScPopupMenu
      v-if="overflow.length"
      :items="overflowItems"
      align="end"
      @select="emit('select', $event)"
    >
      <template #trigger="{ bind }">
        <ScButton v-bind="bind" class="sc-toolbar-actions__more">
          {{ $t("common.action.more") }}<span class="sc-popup-menu__caret" />
        </ScButton>
      </template>
    </ScPopupMenu>
  </div>
</template>

<style scoped>
.sc-toolbar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
</style>
