// 文件空间与列表：本地 / 远端 / 私密 / 回收站 / 表格
export default {
  // files.action
  "files.action.newFolder": "新增目錄",

  // files.field
  "files.field.folderNamePlaceholder": "目錄名稱",
  "files.field.localPath": "本機路徑",
  "files.field.newNamePlaceholder": "新名稱",
  "files.field.virtualPath": "虛擬路徑",

  // files.list
  "files.list.empty": "目前目錄為空",
  "files.list.itemCount": "{count} 項",
  "files.list.nextPage": "下一頁",
  "files.list.prevPage": "上一頁",

  // files.preview
  "files.preview.noFile": "沒有可預覽的檔案，請從同步檔案清單中選擇檔案。",

  // files.private
  "files.private.checking": "正在驗證口令...",
  "files.private.confirmPasscode": "確認口令",
  "files.private.description": "存取受保護的私密檔案區域。",
  "files.private.enterPasscode": "請輸入口令",
  "files.private.enterTip": "請輸入私密存取口令",
  "files.private.lengthHint": "口令長度為 4-32 位",
  "files.private.lock": "鎖定",
  "files.private.mismatch": "兩次輸入的口令不一致",
  "files.private.newPasscode": "新口令",
  "files.private.passcode": "存取口令",
  "files.private.setupHint": "首次使用，請設定 4-32 位存取口令",
  "files.private.setupTip": "首次使用，請設定私密存取口令",
  "files.private.setupTitle": "設定私密口令",
  "files.private.setupUnlock": "設定並解鎖",
  "files.private.submitting": "提交中...",
  "files.private.unlock": "解鎖",
  "files.private.unlockFailed": "解鎖失敗，請重試",

  // files.remote
  "files.remote.deleteConfirm": "確定刪除選取的 {count} 項嗎？此操作無法復原。",
  "files.remote.deleteSuccess": "已刪除選取項",
  "files.remote.description": "瀏覽 NAS 伺服器上的檔案與資料夾。",
  "files.remote.devices": "裝置",
  "files.remote.folderCreated": "目錄已建立",
  "files.remote.openWithSystem": "使用系統應用程式開啟",
  "files.remote.opening": "正在準備檔案...",
  "files.remote.renameSuccess": "更名成功",
  "files.remote.unknownMessage": "「{name}」的類型不支援內建預覽，是否使用系統預設應用程式開啟？",
  "files.remote.unknownTitle": "無法預覽此檔案",
  "files.remote.unsupported": "該檔案類型暫不支援預覽",

  // files.table
  "files.table.columnAuto": "自動",
  "files.table.columnReset": "恢復預設",
  "files.table.columns": "列設定",
  "files.table.emptyFiltered": "無符合結果",
  "files.table.exportCsv": "匯出 CSV",
  "files.table.exportJson": "匯出 JSON",
  "files.table.exported": "已匯出至 {path}",
  "files.table.pageInfo": "第 {page} / {pages} 頁",
  "files.table.searchPlaceholder": "搜尋檔案名稱",
  "files.table.summary": "共 {total} 項，已選 {selected} 項",

  // files.trash
  "files.trash.clear": "清空",
  "files.trash.columns": "欄位設定",
  "files.trash.confirmClearAll": "確定要清空回收筒嗎？清空後無法復原！",
  "files.trash.confirmClearSelected": "確定要清空選取項嗎？清空後無法復原！",
  "files.trash.deletedAt": "刪除時間",
  "files.trash.description": "檢視並復原已刪除的檔案。",
  "files.trash.empty": "回收筒為空",
  "files.trash.restoreSelected": "復原選取",
  "files.trash.selectRestore": "請選擇要復原的記錄",
  "files.trash.title": "回收筒",

  // files.meta（檔案級 TAG 與備註）
  "files.meta.title": "標籤與備註",
  "files.meta.tags": "標籤",
  "files.meta.remark": "備註說明",
  "files.meta.addTag": "新增標籤",
  "files.meta.newTag": "建立標籤",
  "files.meta.tagName": "標籤名稱",
  "files.meta.tagPlaceholder": "輸入標籤名稱，Enter 建立並新增",
  "files.meta.noTags": "暫無標籤",
  "files.meta.removeTag": "移除標籤",
  "files.meta.removeTagConfirm": "確定移除「{name}」標籤嗎？僅解除關聯，不會刪除原檔案。",
  "files.meta.noRemark": "暫無備註",
  "files.meta.remarkPlaceholder": "輸入備註說明（最多 1000 字）",
  "files.meta.saved": "已儲存",
  "files.meta.batchHint": "目前選取 {count} 個檔案，僅修改中繼資料，不變動原檔案",
  "files.meta.unavailable": "伺服器尚未啟用檔案標籤與備註",
  "files.meta.autoTag": "自動標籤",
  "files.meta.manualTag": "手動標籤",
  "files.meta.manageTags": "管理標籤",
  "files.meta.renameTag": "重新命名標籤",
  "files.meta.deleteTag": "刪除標籤",
  "files.meta.deleteTagConfirm": "刪除標籤「{name}」會移除所有檔案的該標籤關聯，不會刪除原檔案。確定繼續嗎？",
  "files.meta.metaOnly": "僅修改中繼資料，不會重新命名、移動或刪除原檔案",
  "files.meta.charCount": "{count} / 1000",
  "files.meta.selectTag": "選擇現有標籤或輸入新標籤",
};
