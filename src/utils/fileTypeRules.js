/**
 * 用户可维护的文件类型规则（服务端 scm_res_ext）。
 * 服务端是唯一权威规则源：在线全量拉取覆盖，离线读同 host + server_id 快照，
 * 无快照时按「未知」处理（不回退客户端内置后缀表）。
 * 仅用于 kind=0 时的图标与后缀兜底；预览分流统一以 kind 优先（见 media.js），
 * 在线规则未命中时回退服务端默认后缀表副本（见 defaultFileKinds.js）。
 * 纯模块状态（不用 Vue ref），避免 fileIcon.js 在渲染热路径上产生响应式开销。
 */
import { resExtRules, resExtRulesClear } from "@/api";
import { DEFAULT_EXT_KINDS, extOf } from "./defaultFileKinds";

let rules = [];
let loaded = false;
let stale = false;
let pending = null;

function normalize(list) {
  const seen = new Set();
  return (Array.isArray(list) ? list : [])
    .map((item) => ({
      codec: String(item?.codec ?? "").trim().toLowerCase().replace(/^\./, ""),
      kind: Number(item?.kind ?? 0),
      namec: String(item?.namec ?? ""),
      mime: String(item?.mime ?? ""),
    }))
    .filter((item) => item.codec && item.kind > 0 && !seen.has(item.codec) && seen.add(item.codec));
}

/** 拉取并缓存服务端规则；force 为 true 时刷新（联网恢复 / 切换服务器后）。 */
export async function loadFileTypeRules(force = false) {
  if (loaded && !force && !stale) {
    return rules;
  }
  if (pending) {
    return pending;
  }
  pending = resExtRules()
    .then((res) => {
      rules = normalize(res?.rules);
      stale = Boolean(res?.stale);
      loaded = true;
      return rules;
    })
    .catch(() => {
      rules = [];
      stale = true;
      loaded = false;
      return rules;
    })
    .finally(() => {
      pending = null;
    });
  return pending;
}

/** 切换服务器或登出时清空缓存与离线快照，避免沿用上一台服务端的规则。 */
export function clearFileTypeRules() {
  rules = [];
  loaded = false;
  stale = false;
  pending = null;
  return resExtRulesClear().catch(() => {});
}

/** 当前规则是否来自离线快照（可用于顶栏离线提示）。 */
export function rulesStale() {
  return stale;
}

/** 按扩展名取 kind：在线用户规则优先，未命中回退服务端默认后缀表副本。 */
export function kindOfExt(name) {
  const ext = extOf(name);
  if (!ext) {
    return 0;
  }
  return rules.find((item) => item.codec === ext)?.kind ?? DEFAULT_EXT_KINDS.get(ext) ?? 0;
}
