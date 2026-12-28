/**
 * 文件级 TAG 与备注说明的共享逻辑层（无界面代码）。
 * 能力探测结果由 session 启动时加载；T0 服务端接口未就绪时入口默认隐藏。
 */
import { reactive } from "vue";
import {
  fileMetaCapabilities,
  fileTagDict,
  fileTagCreate,
  fileTagRename,
  fileTagDelete,
  fileTagList,
  fileTaggedFiles,
  fileTagAdd,
  fileTagAddByName,
  fileTagRemove,
  fileRemarkGet,
  fileRemarkSet,
} from "@/api";

export const fileMetaCaps = reactive({ tags: false, remark: false });

let loaded = false;
let pending = null;

/** 拉取并缓存服务端元数据能力；force 为 true 时刷新。 */
export async function loadFileMetaCaps(force = false) {
  if (loaded && !force) {
    return fileMetaCaps;
  }
  if (pending) {
    return pending;
  }
  pending = fileMetaCapabilities()
    .then((result) => {
      fileMetaCaps.tags = Boolean(result?.tags);
      fileMetaCaps.remark = Boolean(result?.remark);
      loaded = true;
      return fileMetaCaps;
    })
    .catch(() => {
      fileMetaCaps.tags = false;
      fileMetaCaps.remark = false;
      loaded = false;
      return fileMetaCaps;
    })
    .finally(() => {
      pending = null;
    });
  return pending;
}

/** 切换服务器或登出时清空能力缓存。 */
export function clearFileMetaCaps() {
  fileMetaCaps.tags = false;
  fileMetaCaps.remark = false;
  loaded = false;
  pending = null;
}

/** 服务是否支持任意文件元数据能力。 */
export function fileMetaEnabled() {
  return fileMetaCaps.tags || fileMetaCaps.remark;
}

/** 限制并发批量拉取，避免一次对几十个文件发起过多请求。 */
async function mapLimited(items, limit, worker) {
  const results = new Array(items.length);
  let cursor = 0;
  const runners = Array.from({ length: Math.min(limit, items.length) }, async () => {
    while (cursor < items.length) {
      const index = cursor++;
      results[index] = await worker(items[index], index);
    }
  });
  await Promise.all(runners);
  return results;
}

/** 加载标签字典。 */
export async function loadTagDict(key = "") {
  return fileTagDict(key);
}

/** 新建标签字典；返回新建记录，供调用方直接加入选中项。 */
export async function createTag(namec) {
  await fileTagCreate(namec);
  const dict = await fileTagDict();
  return dict.find((item) => item.namec === namec) ?? null;
}

/** 标签字典重命名。 */
export async function renameTag(id, namec) {
  await fileTagRename(id, namec);
}

/** 删除标签字典（关联由服务端清理）。 */
export async function deleteTag(ids) {
  await fileTagDelete(ids);
}

/** 单文件标签关联列表。 */
export async function loadFileTags(resId) {
  return fileTagList(resId);
}

/** 关联条目的 tag_id 归一化，兼容 Rust 下发 snake_case / camelCase。 */
function tagIdOf(ref) {
  return String(ref?.tag_id ?? ref?.tagId ?? "");
}

/** 批量加载多个文件的标签（并集 + 每个文件的关联 id）。 */
export async function loadBatchFileTags(resIds) {
  const ids = [...new Set(resIds.map(String).filter(Boolean))];
  const lists = await mapLimited(ids, 6, (id) =>
    fileTagList(id).catch(() => []),
  );
  const byId = {};
  const union = new Map();
  ids.forEach((id, index) => {
    const list = Array.isArray(lists[index]) ? lists[index] : [];
    byId[id] = list;
    for (const ref of list) {
      const key = tagIdOf(ref);
      if (!key || union.has(key)) {
        continue;
      }
      union.set(key, {
        tag_id: key,
        namec: ref.namec,
        source: ref.source,
      });
    }
  });
  return { byId, union: [...union.values()] };
}

/** 给 1~N 个文件打已有标签；跳过已有关联（幂等）。 */
export async function attachTag(resIds, tag, byId = null) {
  const ids = [...new Set(resIds.map(String).filter(Boolean))];
  const tagId = String(tag?.tag_id ?? tag?.tagId ?? tag?.id ?? "");
  const namec = String(tag?.namec ?? "");
  for (const resId of ids) {
    const exists = byId?.[resId]?.some((ref) => tagIdOf(ref) === tagId);
    if (exists) {
      continue;
    }
    if (tagId) {
      await fileTagAdd(resId, tagId);
    } else if (namec.trim()) {
      await fileTagAddByName(resId, namec.trim());
    }
  }
}

/** 移除文件标签关联（只解除关联，不删原文件）。 */
export async function detachTags(refs) {
  const ids = refs.map((ref) => String(ref.id)).filter(Boolean);
  if (ids.length) {
    await fileTagRemove(ids);
  }
}

/** 查询按标签过滤的文件（相册传 kind=41）。 */
export async function loadTaggedFiles(tagId, kind = null, page = 1, limit = 30) {
  return fileTaggedFiles(tagId, kind, page, limit);
}

/** 读取单文件备注。 */
export async function loadFileRemark(resId) {
  const result = await fileRemarkGet(resId);
  return String(result?.remark ?? "");
}

/** 保存单文件备注。 */
export async function saveFileRemark(resId, remark) {
  await fileRemarkSet(resId, remark);
}
