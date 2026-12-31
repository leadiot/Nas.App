import { Channel, invoke as tauriInvoke } from "@tauri-apps/api/core";
import { t } from "@/i18n";
import { ROOT_DIR_ID } from "@/enums";

function invoke(command, args) {
  // 浏览器预览没有 Tauri 运行时，避免抛出难以理解的 TypeError
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return Promise.reject(new Error(t("api.client.previewOnly")));
  }

  return tauriInvoke(command, args);
}

export function ping() {
  return invoke("ping");
}

// 局域网服务发现与服务器地址切换
export function lanScan(port = 9999) {
  return invoke("lan_scan", { port });
}

export function localIpv4Addresses() {
  return invoke("local_ipv4_addresses");
}

export function serverSwitchHost(host) {
  return invoke("server_switch_host", { host });
}

export function getAppInfo() {
  return invoke("app_info");
}

/** 返回 { environment, debugBuild }，分别表示运行环境与构建形态。 */
export function getRuntimeInfo() {
  return invoke("runtime_info");
}

/** 用户维护的后缀 → 文件类型规则，返回 { rules, stale }（stale 表示来自离线快照）。 */
export function resExtRules() {
  return invoke("res_ext_rules");
}

/** 登出时清除本地规则缓存与离线快照。 */
export function resExtRulesClear() {
  return invoke("res_ext_rules_clear");
}

// 相册强类型契约：group 为 date / tag / album / faceGroup
export function photoGroups(group, page = 1, limit = 50, key = "") {
  return invoke("photo_groups", { group, page, limit, key });
}

export function photoGroupImages(group, id, fallbackValue = "", page = 1, limit = 30) {
  return invoke("photo_group_images", { group, id, fallbackValue, page, limit });
}

export function photoAllImages(page = 1, limit = 30, key = "") {
  return invoke("photo_all_images", { page, limit, key });
}

export function photoSearch(filter) {
  return invoke("photo_search", { filter });
}

export function photoAlbumCreate(namec) {
  return invoke("photo_album_create", { namec });
}

export function photoAlbumRename(id, namec) {
  return invoke("photo_album_rename", { id, namec });
}

export function photoAlbumDelete(ids) {
  return invoke("photo_album_delete", { ids });
}

export function photoAlbumAdd(headerId, resId, namec) {
  return invoke("photo_album_add", { headerId, resId, namec });
}

export function photoAlbumRemove(ids) {
  return invoke("photo_album_remove", { ids });
}

export function photoAlbumRemoveRes(headerId, resIds) {
  return invoke("photo_album_remove_res", { headerId, resIds });
}

export function photoAlbumDetails(headerId) {
  return invoke("photo_album_details", { headerId: String(headerId) });
}

export function photoFaceGroupRename(id, namec) {
  return invoke("photo_face_group_rename", { id, namec });
}

export function photoAutoTags(resId) {
  return invoke("photo_auto_tags", { resId: String(resId) });
}

// 文件级 TAG 与备注说明（作用于 res_id，覆盖所有远端文件类型）
export function fileMetaCapabilities() {
  return invoke("file_meta_capabilities");
}

export function fileTagDict(key = "") {
  return invoke("file_tag_dict", { key });
}

export function fileTagCreate(namec) {
  return invoke("file_tag_create", { namec });
}

export function fileTagRename(id, namec) {
  return invoke("file_tag_rename", { id, namec });
}

export function fileTagDelete(ids) {
  return invoke("file_tag_delete", { ids });
}

export function fileTagList(resId) {
  return invoke("file_tag_list", { resId: String(resId) });
}

export function fileTaggedFiles(tagId, kind = null, page = 1, limit = 30) {
  return invoke("file_tagged_files", { tagId: String(tagId), kind, page, limit });
}

export function fileTagAdd(resId, tagId) {
  return invoke("file_tag_add", { resId: String(resId), tagId: String(tagId) });
}

export function fileTagAddByName(resId, namec) {
  return invoke("file_tag_add_by_name", { resId: String(resId), namec });
}

export function fileTagRemove(ids) {
  return invoke("file_tag_remove", { ids });
}

export function fileRemarkGet(resId) {
  return invoke("file_remark_get", { resId: String(resId) });
}

export function fileRemarkSet(resId, remark) {
  return invoke("file_remark_set", { resId: String(resId), remark });
}

// 首页信息条：Rust 代理远端 JSON 并缓存图片，WebView 只读取本地文件
export function homeTicker() {
  return invoke("home_ticker");
}

// 搜索页本地结果（nas_res_file 模糊匹配，可按文档分类过滤）
export function localSearch(keyword, limit = 50, kind = 0) {
  return invoke("local_search", { keyword, limit, kind });
}

// 首页「最近看过」：本地记录用户实际打开的文件
export function accessHistoryAdd(input) {
  return invoke("access_history_add", { input });
}

export function accessHistoryList(limit = 30) {
  return invoke("access_history_list", { limit });
}

export function accessHistoryClear() {
  return invoke("access_history_clear");
}

// 首页搜索历史
export function searchHistoryAdd(keyword) {
  return invoke("search_history_add", { keyword });
}

export function searchHistoryList(limit = 20) {
  return invoke("search_history_list", { limit });
}

export function searchHistoryClear() {
  return invoke("search_history_clear");
}

// 首页快捷入口个性化：本地状态、使用频次与自定义排序
// 当前端/系统标识（desktop:windows / mobile:android 等），供应用目录平台过滤。
export function appPlatform() {
  return invoke("app_platform");
}

export function quickEntriesList() {
  return invoke("quick_entries_list");
}

export function quickEntryUse(code) {
  return invoke("quick_entry_use", { code });
}

export function quickEntriesSave(items) {
  return invoke("quick_entries_save", { items });
}

export function quickEntriesUsageReset() {
  return invoke("quick_entries_usage_reset");
}

export function openAppDir(kind) {
  return invoke("open_app_dir", { kind });
}

/** 开发者工具开关，仅桌面端有效；移动端命令不存在，调用方需忽略失败。 */
export function setDevtools(enabled) {
  return invoke("set_devtools", { enabled });
}

/** 切换托盘菜单文案，仅桌面端有效；移动端命令不存在，调用方需忽略失败。 */
export function setTrayLanguage(locale) {
  return invoke("tray_set_language", { locale });
}

export function getConfig() {
  return invoke("config_get");
}

export function saveConfig(config) {
  return invoke("config_set", { config });
}

export function getUpdateConfig() {
  return invoke("update_config");
}

export function getSetting(key) {
  return invoke("setting_get", { key });
}

export function setSetting(key, value) {
  return invoke("setting_set", { key, value });
}

export function appExit() {
  return invoke("app_exit");
}

/** 关闭确认对话框决策：action 为 hide / quit，remember 表示记住偏好。 */
export function closeDecide(action, remember) {
  return invoke("close_decide", { action, remember });
}

export function terminalStatus() {
  return invoke("terminal_status");
}

export function terminalBind(host, codes, pass) {
  return invoke("terminal_bind", { host, codes, pass });
}

export function terminalRefresh() {
  return invoke("terminal_refresh");
}

export function terminalLogout() {
  return invoke("terminal_logout");
}

export function folderConfigList() {
  return invoke("folder_config_list");
}

export function folderConfigSync() {
  return invoke("folder_config_sync");
}

export function remoteList(space, dirId, page = 1, limit = 50, secret = "", key = "") {
  return invoke("remote_list", { space, dirId, page, limit, secret, key });
}

// 按文件类型分页浏览文档库（文本/图片/音频/视频/办公/归档）。
export function docList(kind, dirId = "0", page = 1, limit = 50, key = "") {
  return invoke("doc_list", { kind, dirId, page, limit, key });
}

export function remoteCreateFolder(space, dirId, name, secret = "") {
  return invoke("remote_create_folder", { space, dirId, name, secret });
}

export function remoteMoveInSecret(secret, ids, dirId = ROOT_DIR_ID, overwrite = false) {
  return invoke("remote_move_in_secret", {
    secret,
    ids: ids.map(String),
    dirId: String(dirId),
    overwrite,
  });
}

export function remoteMove(ids, dirId, secret = "", overwrite = false) {
  return invoke("remote_move", {
    ids: ids.map(String),
    dirId: String(dirId),
    secret,
    overwrite,
  });
}

export function remoteMoveCheck(ids, dirId, secret = "") {
  return invoke("remote_move_check", {
    ids: ids.map(String),
    dirId: String(dirId),
    secret,
  });
}

export function remoteDirChildren(space, dirId = ROOT_DIR_ID, page = 1, limit = 50, secret = "") {
  return invoke("remote_dir_children", { space, dirId, page, limit, secret });
}

export function remoteRename(space, id, name) {
  return invoke("remote_rename", { space, id, name });
}

// 服务端删除是统一接口（软删除进回收站），不按空间分路由，无需传 space。
export function remoteDelete(ids) {
  return invoke("remote_delete", { ids });
}

export function remoteMediaUrl(id, ticket = "") {
  return invoke("remote_media_url", { id, ticket });
}

// 图片预览与音视频播放统一使用 Df 下载地址（支持 Range 流式输出），与原生播放器一致。
export function remoteDownloadUrl(id, ticket = "") {
  return invoke("remote_download_url", { id, ticket });
}

export function remoteText(id, ticket = "") {
  return invoke("remote_text", { id, ticket });
}

export function remoteOpen(id, name, ticket = "") {
  return invoke("remote_open", { id, name, ticket });
}

// 设为壁纸：远端文件按编号下载到临时目录后设置；本地文件直接使用其路径。
export function setWallpaper(id, name) {
  return invoke("set_wallpaper", { id, name, path: "" });
}

export function setWallpaperFromPath(path, name) {
  return invoke("set_wallpaper", { id: "", name, path });
}

export function secretStatus() {
  return invoke("secret_status");
}

export function secretUnlock(passcode, setup = false) {
  return invoke("secret_unlock", { passcode, setup });
}

// 为私密文件批量签发短票（绑定 userId + fileId，仅内存使用）。
export function secretTicket(ids, secret) {
  return invoke("secret_ticket", { ids: ids.map(String), secret });
}

// 锁屏时清理系统打开留下的私密临时明文副本。
export function secretClearOpenCache() {
  return invoke("secret_clear_open_cache");
}

// 上传前批量校验本地文件（名称 / 大小 / 20 MB 上限），供确认弹层展示。
export function remoteUploadStat(paths) {
  return invoke("remote_upload_stat", { paths });
}

// 请求取消指定上传任务；uploadId 由前端生成并随上传命令下发。
export function remoteUploadCancel(uploadId) {
  return invoke("remote_upload_cancel", { uploadId });
}

// 全空间手动上传（桌面路径版，含分片与进度回调），不落本地临时副本。
export function remoteUploadFiles(space, dirId, paths, secret = "", onProgress = null, overwrite = false, uploadId = "") {
  const channel = createChannel();
  if (typeof onProgress === "function") {
    channel.onmessage = onProgress;
  }
  return invoke("remote_upload_files", {
    space,
    secret,
    dirId: String(dirId),
    paths,
    overwrite,
    uploadId,
    onProgress: channel,
  });
}

// 全空间手动上传（WebView File 内容版，移动端使用）：以 base64 传字节给 Rust，不落本地副本。
export function remoteUploadBytes(space, dirId, files, secret = "", onProgress = null, overwrite = false, uploadId = "") {
  const channel = createChannel();
  if (typeof onProgress === "function") {
    channel.onmessage = onProgress;
  }
  return invoke("remote_upload_bytes", {
    space,
    secret,
    dirId: String(dirId),
    files,
    overwrite,
    uploadId,
    onProgress: channel,
  });
}

export function trashRestore(ids) {
  return invoke("trash_restore", { ids });
}

export function trashClear(ids) {
  return invoke("trash_clear", { ids });
}

// 文件分享：链接由服务端按 ShareBaseUrl 生成，客户端不自行拼接。
export function remoteShareCreate(resId, maxUses = 0, expireTime = 0, note = "") {
  return invoke("remote_share_create", { resId: String(resId), maxUses, expireTime, note });
}

export function remoteShareList(page = 1, limit = 50) {
  return invoke("remote_share_list", { page, limit });
}

export function remoteShareRevoke(ids) {
  return invoke("remote_share_revoke", { ids });
}

export function syncFolderList(page = 1, limit = 0) {
  return invoke("sync_folder_list", { page, limit });
}

/** 同步文件列表：直接读本地资源台账，按同步目录与父级目录过滤，不遍历文件系统。 */
export function syncFileList(folderId, dirId = "", keyword = "") {
  return invoke("sync_file_list", { folderId, dirId, keyword });
}

export function syncFolderSave(input) {
  return invoke("sync_folder_save", { input });
}

/** 同步目录规则：从本地规则表读取多行文本。 */
export function syncRuleList(folderId) {
  return invoke("sync_rule_list", { folderId });
}

/** 替换目录规则，返回 { version, backedUp }。 */
export function syncRuleSave(folderId, text) {
  return invoke("sync_rule_save", { folderId, text });
}

/** 从本地文本文件导入规则内容，仅返回文本。 */
export function syncRuleImport(path) {
  return invoke("sync_rule_import", { path });
}

/** 加规则时删除：按台账记录入队删除日志，只移除远端文件。 */
export function syncRuleDeleteFile(folderId, resId) {
  return invoke("sync_rule_delete_file", { folderId, resId });
}

/** 预览本次规则命中的台账数量，返回 { matched, dirs }。 */
export function syncRuleDeletePreview(folderId, rule) {
  return invoke("sync_rule_delete_preview", { folderId, rule });
}

/** 按本次规则批量入队远端删除，返回 { matched, queued, skipped }。 */
export function syncRuleDeleteMatching(folderId, rule) {
  return invoke("sync_rule_delete_matching", { folderId, rule });
}

/** 可一键添加的常用目录（设备上存在且尚未配置同步）。 */
export function syncCommonFolderCandidates() {
  return invoke("sync_common_folder_candidates");
}

/** 从服务端恢复本机同步目录配置，返回 { restored, skipped }。 */
export function syncFolderRestore() {
  return invoke("sync_folder_restore");
}

export function syncFolderSetEnabled(id, enabled) {
  return invoke("sync_folder_set_enabled", { id, enabled });
}

export function syncFolderDelete(id) {
  return invoke("sync_folder_delete", { id });
}

export function syncLogList(params) {
  return invoke("sync_log_list", params);
}

export function syncLogDelete(ids) {
  return invoke("sync_log_delete", { ids });
}

export function syncLogClear(keepDays) {
  return invoke("sync_log_clear", { keepDays });
}

export function syncLogRetry(ids) {
  return invoke("sync_log_retry", { ids });
}

export function localRoots() {
  return invoke("local_roots");
}

export function localHome() {
  return invoke("local_home");
}

export function localList(path = "") {
  return invoke("local_list", { path });
}

export function localDelete(path) {
  return invoke("local_delete", { path });
}

export function syncStatus(page = 1, limit = 0) {
  return invoke("sync_status", { page, limit });
}

/** 同步闸门状态：在线/计费/仅 WiFi/是否暂停及原因，供列表展示暂停提示。 */
export function syncNetState() {
  return invoke("sync_net_state");
}

/** Android 前台保活桥接：桌面端/浏览器预览没有该接口，忽略即可。 */
function syncBridge(action) {
  try {
    window.__nasSync?.[action]?.();
  } catch {
    // 桥接失败不应阻断同步本身
  }
}

/** Android 音频播放桥接：桌面端/浏览器预览没有该接口，返回 false 走本地引擎。 */
export function audioBridge(action, payload) {
  try {
    if (typeof window === "undefined" || !window.__nasAudio) return false;
    // 无参命令必须真正零参调用：显式传 undefined 会被 WebView 当成一个参数，导致 Java 方法匹配失败。
    if (payload === undefined) window.__nasAudio[action]();
    else window.__nasAudio[action](JSON.stringify(payload));
    return true;
  } catch {
    return false;
  }
}

export async function syncStart(folderId) {
  syncBridge("start");
  return invoke("sync_start", { folderId });
}

export async function syncStop(folderId) {
  const result = await invoke("sync_stop", { folderId });
  const status = await syncStatus();
  if (!status.items?.some((item) => item.watch === 1)) {
    syncBridge("stop");
  }
  return result;
}

export function syncScan(folderId) {
  return invoke("sync_scan", { folderId });
}

/** 立即处理待同步队列（只同步已有队列，不扫描；成功返回时排水或遇退避结束）。 */
export function syncRun(folderId) {
  return invoke("sync_run", { folderId });
}

/** 相册备份授权范围：granted 为可备份，partial 表示只授权了部分照片。 */
export function mediaAccessStatus() {
  return invoke("media_access_status");
}

export function mediaRequestAccess() {
  return invoke("media_request_access");
}

/** 文件访问权限状态（Android）：granted 为真即可读写共享存储；其他平台恒为真。 */
export function storagePermissionCheck() {
  return invoke("storage_permission_check");
}

/** 引导用户开启文件访问权限，返回当前状态。 */
export function storagePermissionRequest() {
  return invoke("storage_permission_request");
}

export function noteList(keyword = "") {
  return invoke("note_list", { keyword: keyword || undefined });
}

export function noteGet(id) {
  return invoke("note_get", { id });
}

export function noteSave(input) {
  return invoke("note_save", { input });
}

export function noteDelete(ids) {
  return invoke("note_delete", { ids });
}

export function noteSync() {
  return invoke("note_sync");
}

export function noteCatList() {
  return invoke("note_cat_list");
}

export function noteCatSave(input) {
  return invoke("note_cat_save", { input });
}

export function noteCatDelete(id) {
  return invoke("note_cat_delete", { id });
}

export function contactList() {
  return invoke("contact_list");
}

export function contactGet(id) {
  return invoke("contact_get", { id });
}

export function contactSave(input) {
  return invoke("contact_save", { input });
}

export function contactDelete(ids) {
  return invoke("contact_delete", { ids });
}

export function contactImport(inputs) {
  return invoke("contact_import", { inputs });
}

export function contactSync() {
  return invoke("contact_sync");
}

export function contactSystemImport() {
  return invoke("contact_system_import");
}

export function contactSystemExport(ids) {
  return invoke("contact_system_export", { ids });
}

export function smsList() {
  return invoke("sms_list");
}

export function smsGet(id) {
  return invoke("sms_get", { id });
}

export function smsSave(input) {
  return invoke("sms_save", { input });
}

export function smsDelete(ids) {
  return invoke("sms_delete", { ids });
}

export function smsImport(inputs) {
  return invoke("sms_import", { inputs });
}

export function smsSync() {
  return invoke("sms_sync");
}

export function smsSystemImport() {
  return invoke("sms_system_import");
}

export function smsSystemExport(ids) {
  return invoke("sms_system_export", { ids });
}

export function otpList() {
  return invoke("otp_list");
}

export function otpGet(id) {
  return invoke("otp_get", { id });
}

export function otpSave(input) {
  return invoke("otp_save", { input });
}

export function otpDelete(ids) {
  return invoke("otp_delete", { ids });
}

/** 导入旧版设置里缓存的令牌（app.totp.entries）。 */
export function otpImport(inputs) {
  return invoke("otp_import", { inputs });
}

export function otpSync() {
  return invoke("otp_sync");
}

export function textRead(path) {
  return invoke("text_read", { path });
}

export function textWrite(path, content) {
  return invoke("text_write", { path, content });
}

export function gtdTaskList(handle = null) {
  return invoke("gtd_task_list", { handle });
}

export function gtdTaskSave(input) {
  return invoke("gtd_task_save", { input });
}

export function gtdTaskDelete(ids) {
  return invoke("gtd_task_delete", { ids });
}

export function gtdTaskToggle(id) {
  return invoke("gtd_task_toggle", { id });
}

export function gtdTaskSync() {
  return invoke("gtd_task_sync");
}

export function gtdDetailList(headerId) {
  return invoke("gtd_detail_list", { headerId });
}

export function gtdDetailSave(input) {
  return invoke("gtd_detail_save", { input });
}

export function gtdDetailDelete(ids) {
  return invoke("gtd_detail_delete", { ids });
}

// 音乐歌单：本地优先，同步走 music_sync（对应服务端 NasSyncMusic* 接口）。
export function musicList(defaultName = "") {
  return invoke("music_list", { defaultName: defaultName || undefined });
}

export function musicCreate(name) {
  return invoke("music_create", { name });
}

/** 编辑歌单：isDefault 传 2 设为默认歌单、1 保持普通，省略则不改动。 */
export function musicRename(id, name, isDefault) {
  return invoke("music_rename", { id, name, isDefault });
}

export function musicDelete(ids) {
  return invoke("music_delete", { ids });
}

export function musicItems(headerId) {
  return invoke("music_items", { headerId });
}

/** 往歌单添加曲目：input 为 { headerId, resId, name, local, url }，local 用 ScmBoolEnum（1 否 / 2 是）。 */
export function musicAdd(input) {
  return invoke("music_add", { input });
}

export function musicRemove(ids) {
  return invoke("music_remove", { ids });
}

/** 默认歌单（我喜欢）里的曲目标识：远端为文件编号，本地文件为路径。 */
export function musicFavorites() {
  return invoke("music_favorites");
}

export function musicFavoriteToggle(input) {
  return invoke("music_favorite_toggle", { input });
}

export function musicSync() {
  return invoke("music_sync");
}

export function autostartGet() {
  return invoke("autostart_get");
}

export function autostartSet(enabled) {
  return invoke("autostart_set", { enabled });
}

export function browserOpen(url) {
  return invoke("browser_open", { url });
}

// Android 应用内更新：复用桌面更新源里的 android 段，下载后交给系统安装器。
export function createChannel() {
  return new Channel();
}

export function mobileUpdateCheck() {
  return invoke("mobile_update_check");
}

export function mobileCanInstall() {
  return invoke("mobile_can_install");
}

export function mobileOpenInstallSettings() {
  return invoke("mobile_open_install_settings");
}

export function mobileDownloadApk({ url, sha256, fileName, channel }) {
  return invoke("mobile_download_apk", { url, sha256, fileName, onEvent: channel });
}

export function mobileVerifyApk(path) {
  return invoke("mobile_verify_apk", { path });
}

export function mobileInstallApk(path) {
  return invoke("mobile_install_apk", { path });
}

// 移动端屏幕方向：true 请求横屏，false 恢复系统默认方向；
// 返回原生层是否已处理，非 Android 平台由前端降级到 Web 能力。
export function setScreenOrientation(landscape) {
  return invoke("set_screen_orientation", { landscape });
}

// 系统分享：notification 面板拉起前由原生层处理链接或缓存文件；
// 返回原生层是否已处理，非 Android 由前端降级 Web Share API。
export function systemShareText(title, text) {
  return invoke("system_share_text", { title, text });
}

export function systemShareFile(title, path) {
  return invoke("system_share_file", { title, path });
}

// 远端文件流式下载到应用缓存目录，供 FileProvider 暴露给系统分享面板。
export function remoteDownloadToCache(id, name, ticket = "") {
  return invoke("remote_download_to_cache", { id: String(id), name, ticket });
}

// 桌面端 portable 免安装版自更新：安装版走 tauri-plugin-updater，
// portable 走下面这组命令（读 latest.json 的 portable 段 + 独立 helper 覆盖）。
export function desktopIsPortable() {
  return invoke("desktop_is_portable");
}

export function desktopUpdateCheck() {
  return invoke("desktop_update_check");
}

export function desktopUpdateDownload({ url, sha256, fileName, channel }) {
  return invoke("desktop_update_download", { url, sha256, fileName, onEvent: channel });
}

export function desktopUpdateInstall(zipPath) {
  return invoke("desktop_update_install", { zipPath });
}
