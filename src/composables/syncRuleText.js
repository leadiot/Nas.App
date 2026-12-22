// 过滤规则文本生成与插入：规则助手与同步文件快捷入口共用。

/** 转义规则中的字面量：反斜杠统一成 /，规则元字符加反斜杠。 */
export function escapeRuleLiteral(raw) {
  let value = String(raw ?? "").trim().replace(/\\/g, "/");
  if (/^[!#]/.test(value)) {
    value = `\\${value}`;
  }
  return value.replace(/([\[\]])/g, "\\$1");
}

/**
 * 相对同步根的路径（去掉 nas:/ 前缀与首尾斜杠）。
 */
function relativePath(entry) {
  return String(entry?.path ?? "")
    .trim()
    .replace(/\\/g, "/")
    .replace(/^nas:\//, "")
    .replace(/^\/+/, "")
    .replace(/\/+$/, "");
}

/**
 * 生成目录排除规则，统一写法避免 `**/` 与普通名两种形式并存造成歧义。
 * @param {string} nameOrPath 目录名或相对路径
 * @param {boolean} anyDepth true=只按目录名匹配任意层级（`.thumbnails/`）；false=锚定根路径（`/a/b/.thumbnails/`）
 */
export function buildDirRule(nameOrPath, anyDepth) {
  const value = String(nameOrPath ?? "")
    .trim()
    .replace(/\\/g, "/")
    .replace(/^\*\*\//, "")
    .replace(/^\/+|\/+$/g, "");
  if (!value) return "";
  const literal = escapeRuleLiteral(value);
  // 未显式指定时：输入只是单个名字（无 /）就按任意层级同名处理，含路径则锚定根。
  const depth = anyDepth === undefined ? !value.includes("/") : anyDepth;
  return depth ? `${literal}/` : `/${literal}/`;
}

/**
 * 从同步文件条目生成排除规则；kind: ext | name | path | dir-any | dir-path。
 * dir-any 按目录名匹配任意层级；dir-path 锚定到该目录的完整相对路径。
 */
export function buildRuleFromEntry(entry, kind) {
  const name = String(entry?.name ?? "");
  if (kind === "ext") {
    const dot = name.lastIndexOf(".");
    if (dot <= 0 || dot === name.length - 1) return "";
    return `*.${name.slice(dot + 1).toLowerCase()}`;
  }
  if (kind === "name") {
    return escapeRuleLiteral(name);
  }
  if (kind === "path") {
    const relative = relativePath(entry);
    return relative ? `/${escapeRuleLiteral(relative)}` : "";
  }
  if (kind === "dir-any") {
    return buildDirRule(name, true);
  }
  if (kind === "dir-path") {
    return buildDirRule(relativePath(entry), false);
  }
  return "";
}

/** 规则文本中是否已有完全相同的规则行（忽略注释与空行）。 */
export function hasRuleLine(text, rule) {
  if (!rule) return false;
  return String(text ?? "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .some((line) => line && !line.startsWith("#") && line === rule);
}

/**
 * 把规则块插入文本：cursor 为 null 时追加到末尾。
 * 返回 { text, cursor }，cursor 指向插入内容末尾，便于调用方恢复光标。
 */
export function insertRuleBlock(text, block, cursor = null) {
  const source = String(text ?? "");
  const at = cursor === null ? source.length : Math.min(Math.max(cursor, 0), source.length);
  const before = source.slice(0, at);
  const after = source.slice(at);
  const prefix = before && !before.endsWith("\n") ? "\n" : "";
  const suffix = after.startsWith("\n\n") ? "" : after.startsWith("\n") ? "\n" : "\n\n";
  const inserted = `${before}${prefix}${block}${suffix}`;
  return { text: `${inserted}${after}`, cursor: inserted.length };
}

/** 规则注释的时间前缀：本地时间 yyyy-MM-dd HH:mm:ss。 */
export function ruleTimePrefix(date = new Date()) {
  const pad = (n) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} `
    + `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

/** 追加一条带注释的规则，返回新文本。 */
export function appendRule(text, rule, comment) {
  if (!rule) return String(text ?? "");
  const block = [comment, rule].filter(Boolean).join("\n");
  return insertRuleBlock(text, block, null).text;
}
