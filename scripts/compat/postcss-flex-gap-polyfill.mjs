/**
 * @compat[webview83] A 类：老版本 WebView 兼容（集中归档于 scripts/compat/）
 *
 * Flex gap 兼容插件（Android WebView 83 / Chromium 83）
 *
 * Chromium 84 才支持 flex 容器的 gap，WebView 83 会整体忽略 gap 声明，
 * 导致组件之间、图标与文字之间、按钮之间的间距全部消失。
 * 本插件在构建期把 flex 容器的 gap 转成直接子元素的 margin，并移除原 gap，
 * 使所有浏览器统一走 margin（避免新旧浏览器间距叠加翻倍）。
 * grid 容器的 gap（Chromium 83 已支持）保持原样。
 *
 * 在 Vue scoped 样式编译后运行，选择器已带 [data-v-xxx]，生成的子元素选择器
 * 不再附加父组件的 scope 属性，因此可命中子组件根元素。
 *
 * 已知局限（移除本插件后自然消失，维护时留意）：
 * - flex-wrap: wrap 时 margin-bottom 会加在最后一个子元素上，视觉上比原生 gap 多一行底部间距；
 * - 直接子元素自身若已有同方向 margin-*，生成规则按源码顺序可能覆盖它；
 * - 用 CSS order 重排的 flex 容器按 DOM 顺序算 :first/:last-child，间距位置可能错配。
 */
const isFlex = (value) => value === "flex" || value === "inline-flex";

/** 提取选择器中的 class 名及其 BEM 基础名（.field--switch -> .field） */
function selectorClasses(selector) {
  const classes = new Set();
  for (const match of selector.matchAll(/\.([A-Za-z_][\w-]*)/g)) {
    const name = match[1];
    classes.add(name);
    const base = name.split("--")[0];
    if (base !== name) classes.add(base);
  }
  return classes;
}

export default function flexGapPolyfill() {
  return {
    postcssPlugin: "nas-flex-gap-polyfill",
    Once(root) {
      const flexSelectors = new Set();
      const flexClasses = new Set();
      const directions = new Map();
      const wraps = new Map();

      // 第一遍：收集 flex 选择器、class 名及方向/换行信息（支持 display 与 gap 分写在不同规则）
      root.walkRules((rule) => {
        const decls = new Map();
        rule.walkDecls((decl) => decls.set(decl.prop.toLowerCase(), decl.value.trim().toLowerCase()));
        const display = decls.get("display");
        if (!isFlex(display)) return;
        for (const selector of rule.selectors) {
          const key = selector.trim();
          flexSelectors.add(key);
          for (const cls of selectorClasses(key)) flexClasses.add(cls);
          if (decls.get("flex-direction")) directions.set(key, decls.get("flex-direction"));
          if (decls.get("flex-wrap")) wraps.set(key, decls.get("flex-wrap"));
        }
      });

      // 第二遍：转换 flex 容器的 gap
      root.walkRules((rule) => {
        const decls = new Map();
        rule.walkDecls((decl) => decls.set(decl.prop.toLowerCase(), decl));

        const gap = decls.get("gap");
        const rowGap = decls.get("row-gap");
        const columnGap = decls.get("column-gap");
        if (!gap && !rowGap && !columnGap) return;

        const display = decls.get("display")?.value.trim().toLowerCase();
        if (display === "grid" || display === "inline-grid") return;

        const selectors = rule.selectors.map((s) => s.trim());
        const hasGrid = Boolean(
          display === "grid" ||
            display === "inline-grid" ||
            decls.get("grid-template-columns") ||
            decls.get("grid-template-rows"),
        );
        const isFlexContainer =
          !hasGrid &&
          (isFlex(display) ||
            selectors.some(
              (selector) =>
                flexSelectors.has(selector) ||
                [...selectorClasses(selector)].some((cls) => flexClasses.has(cls)),
            ));
        if (!isFlexContainer) return;

        let row = "0px";
        let column = "0px";
        if (gap) {
          const parts = gap.value.trim().split(/\s+/);
          row = parts[0];
          column = parts[1] || parts[0];
        }
        if (rowGap) row = rowGap.value.trim();
        if (columnGap) column = columnGap.value.trim();

        // 方向/换行优先取当前规则，缺失时回退到同选择器的其它规则
        const direction =
          decls.get("flex-direction")?.value.trim().toLowerCase() ||
          selectors.map((s) => directions.get(s)).find(Boolean) ||
          "row";
        const wrap =
          decls.get("flex-wrap")?.value.trim().toLowerCase() ||
          selectors.map((s) => wraps.get(s)).find(Boolean) ||
          "nowrap";
        const isWrap = wrap === "wrap" || wrap === "wrap-reverse";

        const margins = [];
        const push = (prop, value) => {
          if (value && value !== "0" && value !== "0px") {
            margins.push({ prop, value });
          }
        };

        if (direction === "column" || direction === "column-reverse") {
          push(direction === "column-reverse" ? "margin-top" : "margin-bottom", row);
          if (isWrap) push("margin-right", column);
        } else {
          push(direction === "row-reverse" ? "margin-left" : "margin-right", column);
          if (isWrap) push("margin-bottom", row);
        }

        // 移除原 gap 声明，避免支持 gap 的浏览器重复叠加间距
        gap?.remove();
        rowGap?.remove();
        columnGap?.remove();

        if (!margins.length) return;

        const reverse = direction === "row-reverse" || direction === "column-reverse";
        const pseudo = reverse ? ":not(:first-child)" : ":not(:last-child)";
        const childSelector = selectors.map((selector) => `${selector} > ${pseudo}`).join(", ");
        rule.after({ selector: childSelector, nodes: margins });
      });
    },
  };
}

flexGapPolyfill.postcss = true;
