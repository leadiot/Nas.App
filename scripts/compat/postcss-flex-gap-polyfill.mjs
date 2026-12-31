/**
 * @compat[webview83] A 类：老版本 WebView 兼容（集中归档于 scripts/compat/）
 *
 * Flex gap 兼容插件（Android WebView 83 / Chromium 83）
 *
 * Chromium 84 才支持 flex 容器的 gap，WebView 83 会整体忽略 gap 声明，
 * 导致组件之间、图标与文字之间、按钮之间的间距全部消失。
 * 本插件在构建期把 flex 容器的 gap 转成直接子元素的 margin，并保留原 gap 声明，
 * 把 margin 回退规则包进 `@supports not (gap: 1px)`：
 * - Chromium 84+（含桌面 WebView2 与已升级的 Android WebView）走原生 gap，
 *   完全不受回退规则影响，也不产生容器负 margin；
 * - WebView 83 忽略 gap，命中 @supports 回退，间距不丢失且不与原生 gap 叠加。
 * grid 容器的 gap（Chromium 83 已支持）保持原样。
 *
 * 在 Vue scoped 样式编译后运行，选择器已带 [data-v-xxx]，生成的子元素选择器
 * 不再附加父组件的 scope 属性，因此可命中子组件根元素。
 *
 * 已知局限（仅 WebView 83 回退分支生效，移除本插件后自然消失，维护时留意）：
 * - flex-wrap: wrap 时行末的非最后一个子元素仍带主轴 margin（如 margin-right），
 *   视觉上比原生 gap 多一行尾间距；交叉轴间距统一加在全部子元素上并由容器负外边距抵消，
 *   避免 align-items: center 下最后一个子元素与其它子元素错位；
 * - 容器负外边距在「wrap 容器自身又是纵向 flex 容器子项」时会缩小其外边距盒，
 *   可能让滚动容器多出约一个交叉轴间距的幽灵溢出（main.css 已对 fill 底栏兜底）；
 * - 直接子元素自身若已有同方向 margin-*，生成规则按源码顺序可能覆盖它；
 * - 用 CSS order 重排的 flex 容器按 DOM 顺序算 :first/:last-child，间距位置可能错配。
 */
import postcss from "postcss";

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
        const wrapMargins = [];
        const push = (target, prop, value) => {
          if (value && value !== "0" && value !== "0px") {
            target.push({ prop, value });
          }
        };

        const isColumn = direction === "column" || direction === "column-reverse";
        if (isColumn) {
          push(isWrap ? wrapMargins : margins, direction === "column-reverse" ? "margin-top" : "margin-bottom", row);
          if (isWrap) push(margins, "margin-right", column);
        } else {
          push(margins, direction === "row-reverse" ? "margin-left" : "margin-right", column);
          if (isWrap) push(wrapMargins, "margin-bottom", row);
        }

        // 保留原 gap：支持 gap 的浏览器走原生实现，下面的 margin 回退只在不支持时生效，
        // 既避免新旧浏览器间距叠加，也避免容器负 margin 污染现代浏览器的布局。
        // 生成的节点沿用原规则的 source，避免下游（Vite url 重写）因缺少 from 而告警
        const src = rule.source;
        const withSource = (nodes) => nodes.map((node) => ({ ...node, source: src }));
        const fallback = postcss.atRule({ name: "supports", params: "not (gap: 1px)", nodes: [], source: src });

        const reverse = direction === "row-reverse" || direction === "column-reverse";
        const pseudo = reverse ? ":not(:first-child)" : ":not(:last-child)";
        if (margins.length) {
          const childSelector = selectors.map((selector) => `${selector} > ${pseudo}`).join(", ");
          fallback.append({ selector: childSelector, nodes: withSource(margins), source: src });
        }
        if (wrapMargins.length) {
          // 交叉轴间距必须施加在全部子元素上，并由容器负外边距抵消：
          // 若只给 :not(:last-child) 加 margin-bottom，align-items: center 下各子元素
          // 的 margin box 高度不一致，最后一个子元素会相对其它按钮错位。
          const allChildSelector = selectors.map((selector) => `${selector} > *`).join(", ");
          fallback.append({ selector: allChildSelector, nodes: withSource(wrapMargins), source: src });
          const offsetProp = isColumn ? "margin-right" : "margin-bottom";
          const offsetValue = `calc(-1 * ${isColumn ? column : row})`;
          fallback.append({ selector: selectors.join(", "), nodes: withSource([{ prop: offsetProp, value: offsetValue }]), source: src });
        }
        if (fallback.nodes.length) {
          rule.after(fallback);
        }
      });
    },
  };
}

flexGapPolyfill.postcss = true;
