/**
 * 为媒体查看器准备一个有限的播放/翻页列表。
 *
 * 原生一次打开整个目录会并发请求几十个下载地址；这里只取当前项前后的少量
 * 邻居，并按小批量解析地址，避免打开一个文件时打满连接。
 */
export async function resolveMediaEntries(rows, urlOf, activeIndex, radius = 4) {
  const list = Array.isArray(rows) ? rows : [];
  const at = Math.max(0, Math.min(Number(activeIndex) || 0, list.length - 1));
  const start = Math.max(0, at - radius);
  const end = Math.min(list.length, at + radius + 1);
  const targets = list.slice(start, end);
  const entries = [];

  // 小批量串行，批内并发，兼顾延迟与连接数。
  for (let offset = 0; offset < targets.length; offset += 3) {
    const batch = targets.slice(offset, offset + 3);
    const urls = await Promise.all(batch.map((item) => urlOf(item.id)));
    batch.forEach((item, index) => {
      const resId = String(item.resId ?? item.id ?? "");
      // 透传原始行全部字段（size / updateTimes / exifJson 等），供信息侧栏展示；
      // path 给播放器显示原图，photoPath 保留服务端虚拟路径。
      // 同时保留删除凭证：远端按 resId 走软删除 + 清空回收站，本地按 path 直接删除。
      entries.push({
        ...item,
        path: urls[index],
        photoPath: item.photoPath ?? item.path,
        name: item.name || "",
        resId,
        local: item.local !== undefined ? Boolean(item.local) : !resId,
      });
    });
  }

  return { entries, index: Math.max(0, at - start) };
}
