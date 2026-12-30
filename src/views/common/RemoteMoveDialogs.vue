<!-- 远端移动统一弹层组：目标目录懒加载树（跨空间 / 仅移入私密含私密）、口令、移出私密与同名覆盖确认。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ConflictConfirmDialog from "@/views/common/ConflictConfirmDialog.vue";
import MoveTargetDialog from "@/views/common/MoveTargetDialog.vue";
import SecretPasscodeDialog from "@/views/common/SecretPasscodeDialog.vue";

defineProps({
  state: { type: Object, required: true },
});
</script>

<template>
  <MoveTargetDialog
    v-model:selected-id="state.targetId"
    :open="state.moveOpen"
    :title="state.moveTitle"
    :busy="state.busy"
    :loading="state.loadingDirs"
    :nodes="state.roots"
    :tree-key="state.treeKey"
    :load-children="state.loadChildren"
    :is-selectable="state.isTargetSelectable"
    :node-label="state.nodeLabel"
    @confirm="state.confirmMove"
    @close="state.closeMove"
    @tree-select="state.onTreeSelect"
    @tree-error="state.onTreeError"
  />
  <SecretPasscodeDialog v-model:open="state.passcodeOpen" @unlocked="state.onUnlocked" />
  <ScDialog :open="state.leaveSecretOpen" :title="$t('files.remote.leaveSecretTitle')"
    @close="state.cancelLeaveSecret">
    <p class="dialog-text">{{ $t("files.remote.leaveSecretConfirm") }}</p>
    <template #actions>
      <ScButton :disabled="state.busy" @click="state.cancelLeaveSecret">
        {{ $t("common.action.cancel") }}
      </ScButton>
      <ScButton type="primary" :disabled="state.busy" :loading="state.busy" :aria-busy="state.busy"
        @click="state.confirmLeaveSecret">
        {{ $t("common.action.confirm") }}
      </ScButton>
    </template>
  </ScDialog>
  <ConflictConfirmDialog
    :open="state.confirmOpen"
    :busy="state.busy"
    :names="state.conflictNames"
    @confirm="state.confirmOverwrite"
    @cancel="state.cancelOverwrite"
  />
</template>
