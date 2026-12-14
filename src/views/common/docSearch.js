import { reactive } from "vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";

// 搜索页的跨页面请求通道：
// - kind：文档分类页进入时携带的分类，独立搜索页据此过滤结果（对齐原生 SearchActivity 接收 kind）。
// - keyword：顶栏 / 首页搜索入口携带的初始关键词。
// - requestId：每次「进入搜索页」递增。搜索页 watch 该序号即可在页签已激活（onActivated 不触发）
//   时也收到新请求，并在首次挂载时按序号补消费一次，不依赖「写 keyword + 消费后置空」的时序。
export const docSearch = reactive({ kind: 0, keyword: "", requestId: 0 });

function notify() {
  docSearch.requestId += 1;
}

/** 文档分类 / 首页搜索栏入口：指定分类、不带关键词，打开搜索页（由调用方 goTo）。 */
export function openDocSearch(kind = 0) {
  docSearch.kind = Number(kind) || 0;
  docSearch.keyword = "";
  notify();
}

/** 全局搜索入口（顶栏）：写入关键词后打开搜索页并直接展示结果。 */
export function openSearch(keyword = "") {
  docSearch.kind = 0;
  docSearch.keyword = String(keyword ?? "").trim();
  notify();
  goTo(PAGE_KEYS.search);
}
