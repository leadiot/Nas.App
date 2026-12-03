import { reactive } from "vue";
import { goTo } from "@/navigate";
import { PAGE_KEYS } from "@/pageKeys";

// 文档页点顶栏搜索后写入当前分类，独立搜索页据此过滤结果（对齐原生 SearchActivity 接收 kind）。
// keyword 用于顶栏/首页搜索入口携带初始关键词，搜索页激活时消费一次。
export const docSearch = reactive({ kind: 0, keyword: "" });

export function openDocSearch(kind = 0) {
  docSearch.kind = Number(kind) || 0;
}

/** 全局搜索入口（顶栏与首页共用）：写入关键词后打开搜索页签。 */
export function openSearch(keyword = "") {
  openDocSearch(0);
  docSearch.keyword = String(keyword ?? "").trim();
  goTo(PAGE_KEYS.search);
}
