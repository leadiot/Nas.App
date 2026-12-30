/**
 * 远端文件直链构造（纯函数，供 <img> 同步绑定使用）。
 * 与 Rust api::api_url 同口径：未写协议默认 http，统一拼 /Api 前缀。
 */

export function remoteFileUrl(host, path) {
  const h = String(host ?? "").trim().replace(/\/+$/, "");
  if (!h) {
    return "";
  }
  const scheme = h.includes("://") ? "" : "http://";
  return `${scheme}${h}/Api${path}`;
}

/** 相册网格缩略图（服务端 Vt 端点，缺失时服务端回退原图）。 */
export function photoThumbUrl(host, resId) {
  const id = String(resId ?? "").trim();
  if (!id) {
    return "";
  }
  // ?v=2 用于绕过旧版 360px JPEG（含透明 PNG 黑底）在 WebView 中 1 天的缓存
  return remoteFileUrl(host, `/NasFile/Vt/${encodeURIComponent(id)}?v=2`);
}

/** 图片查看器原图（Df 端点，支持 Range 流式输出，避免超大图片在 Vf 下查看失败）。 */
export function photoOriginalUrl(host, resId) {
  const id = String(resId ?? "").trim();
  if (!id) {
    return "";
  }
  return remoteFileUrl(host, `/NasFile/Df/${encodeURIComponent(id)}`);
}

/** 人像分组默认头像（face_group.face_id 对应的人脸裁剪图，WebP 保留 Alpha）。 */
export function photoFaceUrl(host, faceId) {
  const id = String(faceId ?? "").trim();
  if (!id || id === "0") {
    return "";
  }
  // ?v=2 绕过旧版 JPEG 人脸图在 WebView 中的缓存
  return remoteFileUrl(host, `/NasFile/Face/${encodeURIComponent(id)}?v=2`);
}
