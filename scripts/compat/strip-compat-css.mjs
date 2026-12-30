/**
 * @compat[webview83] 兼容 CSS 剥离插件（A 类，构建期开关）
 *
 * 当 LEGACY_COMPAT=0 时，删除所有被
 *   /* @compat-block[...] ... /* @end-compat *\/
 * 包裹的 CSS 规则，用于验证「移除老版本兼容后是否仍正常」。
 * 单行 /* @compat[...] ... *\/ 仅作检索标记，不参与自动剥离。
 * 默认（LEGACY_COMPAT!==0）完全透传，不影响产物。
 */
function isCompatStart(text) {
  return /@compat-block\[/.test(text);
}

function isCompatEnd(text) {
  return /@end-compat\b/.test(text);
}

export default function stripCompatCss() {
  return {
    postcssPlugin: "nas-strip-compat-css",
    Once(root) {
      let skipping = false;
      const remove = [];

      root.walk((node) => {
        if (node.type === "comment") {
          if (!skipping && isCompatStart(node.text)) {
            skipping = true;
            remove.push(node);
          } else if (skipping && isCompatEnd(node.text)) {
            skipping = false;
            remove.push(node);
          } else if (skipping) {
            remove.push(node);
          }
          return;
        }
        if (skipping) remove.push(node);
      });

      for (const node of remove) node.remove();
    },
  };
}

stripCompatCss.postcss = true;
