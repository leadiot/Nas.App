// 过滤规则文本生成与插入：规则助手与同步文件快捷入口共用。

/** 转义规则中的字面量：反斜杠统一成 /，规则元字符加反斜杠。 */
export function escapeRuleLiteral(raw) {
  let value = String(raw ?? "").trim().replace(/\\/g, "/");
  if (/^[!#]/.test(value)) {
    value = `\\${value}`;
  }
  return value.replace(/([\[\]])/g, "\\$1");
}

/** 从同步文件条目生成排除规则；kind: ext | name | path | dir。 */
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
  if (kind === "path" || kind === "dir") {
    const relative = String(entry?.path ?? "")
      .trim()
      .replace(/\\/g, "/")
      .replace(/^nas:\//, "")
      .replace(/^\/+/, "")
      .replace(/\/+$/, "");
    if (!relative) return "";
    return `/${escapeRuleLiteral(relative)}${kind === "dir" ? "/" : ""}`;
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

/** 追加一条带注释的规则，返回新文本。 */
export function appendRule(text, rule, comment) {
  if (!rule) return String(text ?? "");
  const block = [comment, rule].filter(Boolean).join("\n");
  return insertRuleBlock(text, block, null).text;
}
