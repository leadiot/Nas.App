/**
 * 便签用的极简 Markdown：只覆盖标题、列表、引用、代码、粗体、斜体、删除线和链接。
 *
 * 安全约定：渲染前先整体转义，之后只生成白名单标签，
 * 因此用户内容里的 HTML 永远不会被当作标签执行，也不依赖额外消毒库。
 */

const ESCAPES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };

function escapeHtml(text) {
  return String(text).replace(/[&<>"]/g, (ch) => ESCAPES[ch]);
}

const SAFE_HREF = /^(https?:\/\/|mailto:|\/)/i;

function renderInline(text) {
  // 行内代码先抽出占位，避免其中的 * ~ 等符号被后续规则改写
  const codes = [];
  let out = text.replace(/`([^`]+)`/g, (_, code) => {
    codes.push(`<code>${code}</code>`);
    return `\u0000${codes.length - 1}\u0000`;
  });

  out = out
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (raw, label, href) =>
      SAFE_HREF.test(href)
        ? `<a href="${href}" target="_blank" rel="noreferrer">${label}</a>`
        : raw,
    )
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/~~([^~]+)~~/g, "<del>$1</del>")
    .replace(/(^|[^*])\*([^*\n]+)\*/g, "$1<em>$2</em>");

  return out.replace(/\u0000(\d+)\u0000/g, (_, index) => codes[Number(index)]);
}

/** 把 Markdown 源码渲染为安全的 HTML 片段。 */
export function renderMarkdown(source) {
  const lines = escapeHtml(source ?? "").replace(/\r\n?/g, "\n").split("\n");
  const html = [];
  let paragraph = [];
  let quote = [];
  let list = "";
  let fence = null;

  const flushParagraph = () => {
    if (paragraph.length) {
      html.push(`<p>${paragraph.map(renderInline).join("<br>")}</p>`);
      paragraph = [];
    }
  };
  const flushQuote = () => {
    if (quote.length) {
      html.push(`<blockquote>${quote.map(renderInline).join("<br>")}</blockquote>`);
      quote = [];
    }
  };
  const flushList = () => {
    if (list) {
      html.push(`</${list}>`);
      list = "";
    }
  };
  const flushAll = () => {
    flushParagraph();
    flushQuote();
    flushList();
  };

  for (const line of lines) {
    if (fence !== null) {
      if (/^\s*```/.test(line)) {
        html.push(`<pre><code>${fence.join("\n")}</code></pre>`);
        fence = null;
      } else {
        fence.push(line);
      }
      continue;
    }

    if (/^\s*```/.test(line)) {
      flushAll();
      fence = [];
      continue;
    }

    if (!line.trim()) {
      flushAll();
      continue;
    }

    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading) {
      flushAll();
      const level = heading[1].length;
      html.push(`<h${level}>${renderInline(heading[2])}</h${level}>`);
      continue;
    }

    if (/^\s*(?:-{3,}|\*{3,})\s*$/.test(line)) {
      flushAll();
      html.push("<hr>");
      continue;
    }

    // 源码已整体转义，行首的 > 会变成 &gt;
    const quoted = /^(?:&gt;|>)\s?(.*)$/.exec(line);
    if (quoted) {
      flushParagraph();
      flushList();
      quote.push(quoted[1]);
      continue;
    }
    flushQuote();

    const bullet = /^\s*[-*+]\s+(.*)$/.exec(line);
    if (bullet) {
      flushParagraph();
      if (list !== "ul") {
        flushList();
        html.push("<ul>");
        list = "ul";
      }
      html.push(`<li>${renderInline(bullet[1])}</li>`);
      continue;
    }

    const ordered = /^\s*\d+[.)]\s+(.*)$/.exec(line);
    if (ordered) {
      flushParagraph();
      if (list !== "ol") {
        flushList();
        html.push("<ol>");
        list = "ol";
      }
      html.push(`<li>${renderInline(ordered[1])}</li>`);
      continue;
    }

    flushList();
    paragraph.push(line);
  }

  if (fence !== null) {
    html.push(`<pre><code>${fence.join("\n")}</code></pre>`);
  }
  flushAll();
  return html.join("");
}

/** 去掉 Markdown 标记，用于列表摘要等纯文本场景。 */
export function markdownToPlainText(source) {
  return String(source ?? "")
    .replace(/```[\s\S]*?```/g, (block) => block.replace(/```/g, ""))
    .replace(/`([^`]+)`/g, "$1")
    .replace(/^#{1,6}\s+/gm, "")
    .replace(/^\s*>\s?/gm, "")
    .replace(/^\s*[-*+]\s+/gm, "")
    .replace(/^\s*\d+[.)]\s+/gm, "")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/(\*\*|~~|\*)([^*~]+)\1/g, "$2")
    .trim();
}

/** 在选区两侧包裹标记；没有选中内容时光标记之间留出光标位置。 */
export function wrapSelection(value, start, end, before, after = before) {
  const selected = value.slice(start, end);
  const head = value.slice(0, start);
  const tail = value.slice(end);
  return {
    value: `${head}${before}${selected}${after}${tail}`,
    start: start + before.length,
    end: start + before.length + selected.length,
  };
}

/** 给选区覆盖的每一行加前缀，用于标题、列表和引用。 */
export function prefixLines(value, start, end, prefix) {
  const lineStart = value.lastIndexOf("\n", start - 1) + 1;
  const lineEnd = value.indexOf("\n", end);
  const stop = lineEnd === -1 ? value.length : lineEnd;
  const block = value.slice(lineStart, stop);
  const plain = block.split("\n").map((line) => `${prefix}${line}`).join("\n");
  return {
    value: value.slice(0, lineStart) + plain + value.slice(stop),
    start: lineStart,
    end: lineStart + plain.length,
  };
}
