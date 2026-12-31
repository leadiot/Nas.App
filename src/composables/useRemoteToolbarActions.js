// 桌面远端空间共用工具条动作清单：常驻主操作 + 收进「更多」菜单的其余动作，三视图口径单一来源。
import { computed } from "vue";
import { REMOTE_TOOLBAR_PRIMARY_KEYS, TOOLBAR_ACTION } from "@/enums";
import { fileMetaCaps } from "@/composables/useFileMeta";
import { REMOTE_SPACES, remoteCapabilities } from "@/composables/useRemoteCapabilities";

export function useRemoteToolbarActions(space, ctx) {
  const actions = computed(() => {
    const caps = remoteCapabilities(space);
    const selected = ctx.selectedIds.value.length;
    const busy = ctx.busy.value;
    const moveBusy = ctx.moveBusy.value;
    const list = [
      {
        key: TOOLBAR_ACTION.UP,
        labelKey: "common.action.up",
        icon: "arrow_upward",
        disabled: !ctx.canGoUp.value || ctx.loading.value,
      },
      {
        key: TOOLBAR_ACTION.CREATE_FOLDER,
        labelKey: "files.action.newFolder",
        icon: "create_new_folder",
        type: "primary",
        disabled: busy || !ctx.canCreate.value,
      },
      {
        key: TOOLBAR_ACTION.UPLOAD,
        labelKey: "common.action.upload",
        icon: "cloud_upload",
        disabled: busy || ctx.uploading.value || !ctx.canUploadHere.value,
      },
    ];

    // 设备 / 公共空间：「移动到」在前，「移入私密」在后
    if (caps.move && space !== REMOTE_SPACES.SECRET) {
      list.push({
        key: TOOLBAR_ACTION.MOVE,
        labelKey: "files.remote.move",
        disabled: busy || moveBusy || selected === 0 || !ctx.canModifySelection.value,
      });
    }
    if (caps.moveInSecret && space !== REMOTE_SPACES.SECRET) {
      list.push({
        key: TOOLBAR_ACTION.MOVE_IN_SECRET,
        labelKey: "files.private.moveToSecret",
        disabled: busy || moveBusy || selected === 0 || !ctx.canModifySelection.value,
      });
    }
    // 私密空间：「移动到」（仅私密目录）在前，「移出私密」在后
    if (caps.move && space === REMOTE_SPACES.SECRET) {
      list.push({
        key: TOOLBAR_ACTION.MOVE_WITHIN_SECRET,
        labelKey: "files.remote.move",
        disabled: busy || moveBusy || selected === 0 || !ctx.canModifySelection.value,
      });
      list.push({
        key: TOOLBAR_ACTION.MOVE,
        labelKey: "files.private.moveOutSecret",
        disabled: busy || moveBusy || selected === 0 || !ctx.canModifySelection.value,
      });
    }
    // 打标签同样受层级写权限约束，且选择集中必须有文档（目录不支持标签）
    if (fileMetaCaps.tags && ctx.canTagSelection.value) {
      list.push({
        key: TOOLBAR_ACTION.ADD_TAG,
        labelKey: "files.meta.addTag",
        disabled: busy,
      });
    }
    list.push(
      {
        key: TOOLBAR_ACTION.RENAME,
        labelKey: "common.action.rename",
        disabled: busy || !ctx.canModifySelection.value || selected !== 1,
      },
      {
        key: TOOLBAR_ACTION.DELETE,
        labelKey: "common.action.delete",
        type: "danger",
        disabled: busy || !ctx.canModifySelection.value || selected === 0,
      }
    );
    return list;
  });

  function onToolbarAction(key) {
    switch (key) {
      case TOOLBAR_ACTION.UP:
        return ctx.goUp();
      case TOOLBAR_ACTION.CREATE_FOLDER:
        return ctx.openCreate();
      case TOOLBAR_ACTION.UPLOAD:
        return ctx.onUpload(ctx.current.value.id);
      case TOOLBAR_ACTION.MOVE_IN_SECRET:
        return ctx.requestMoveInSecret();
      case TOOLBAR_ACTION.MOVE:
        return ctx.requestMove();
      case TOOLBAR_ACTION.MOVE_WITHIN_SECRET:
        return ctx.requestMoveWithinSecret();
      case TOOLBAR_ACTION.ADD_TAG:
        return ctx.openBatchMeta();
      case TOOLBAR_ACTION.RENAME:
        return ctx.openRename();
      case TOOLBAR_ACTION.DELETE:
        return ctx.openDelete();
      default:
        return undefined;
    }
  }

  return {
    actions,
    primaryKeys: REMOTE_TOOLBAR_PRIMARY_KEYS,
    onToolbarAction,
  };
}
