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

/** 图片查看器原图（Vf 端点）。 */
export function photoOriginalUrl(host, resId) {
  const id = String(resId ?? "").trim();
  if (!id) {
    return "";
  }
  return remoteFileUrl(host, `/NasFile/Vf/${encodeURIComponent(id)}`);
}
