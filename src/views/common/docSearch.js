import { reactive } from "vue";

// 文档页点顶栏搜索后写入当前分类，独立搜索页据此过滤结果（对齐原生 SearchActivity 接收 kind）。
export const docSearch = reactive({ kind: 0 });

export function openDocSearch(kind = 0) {
  docSearch.kind = Number(kind) || 0;
}
