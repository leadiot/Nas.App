import { fileURLToPath, URL } from "node:url";
import process from "node:process";
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import flexGapPolyfill from "./scripts/compat/postcss-flex-gap-polyfill.mjs";
import stripCompatCss from "./scripts/compat/strip-compat-css.mjs";

const host = process.env.TAURI_DEV_HOST;
// @compat[webview83] 老版本 WebView 兼容总开关：LEGACY_COMPAT=0 时关闭全部 A 类兼容
// （flex gap polyfill、build.target 降级、@compat-block[...] CSS 块剥离），用于验证移除是否安全。
// B 类平台适配（键盘、安全区桥接、状态栏兜底）不受此开关影响。
const legacyCompat = process.env.LEGACY_COMPAT !== "0";

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [vue()],

  css: {
    postcss: {
      plugins: legacyCompat
        ? [flexGapPolyfill()]
        : [stripCompatCss()],
    },
  },

  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },

  // Android 11（及更早 WebView）真机兼容：Vite 8 默认 baseline-widely-available
  // 为 Chrome 111+，老系统 WebView 解析新语法会直接白屏，这里显式降级。
  build: legacyCompat ? { target: "chrome83" } : {},

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
