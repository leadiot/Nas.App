<!--
 * ScLoadMore —— 移动端上滑加载更多（平台专属，与 ScTable 桌面专属对称）。
 * 交互骨架归组件、业务请求留页面：内部自持哨兵并调用 composables/useLoadMore，
 * 命中且可加载时 emit("load")，由页面在 loadMore() 里发请求；三态文案走
 * common.state.loading / common.state.noMore。ScList 保持不变，本组件只渲染列表尾部一小块。
-->
<script setup>
import { useLoadMore } from "@/composables/useLoadMore";

const props = defineProps({
  /** 是否正在请求下一页。 */
  loading: { type: Boolean, default: false },
  /** 是否还有下一页。 */
  hasMore: { type: Boolean, default: false },
  /** 已加载的数据条数：0 时（首次加载 / 空列表）不渲染尾部文案，仅保留观察哨兵。 */
  count: { type: Number, default: 0 },
});

const emit = defineEmits(["load"]);

// 与页面原先的 useLoadMore(loadMore, () => !loading && canLoadMore) 等价；
// 哨兵由组件自持，页面不再需要自己绑定 ref；$attrs（如 margin-tabbar）自动落到根节点。
const sentinel = useLoadMore(
  () => emit("load"),
  () => props.hasMore && !props.loading,
);
</script>

<template>
  <div ref="sentinel" class="sc-load-more">
    <span v-if="count > 0 && loading">{{ $t("common.state.loading") }}</span>
    <span v-else-if="count > 0 && !hasMore">{{ $t("common.state.noMore") }}</span>
    <slot v-else />
  </div>
</template>

<style scoped>
.sc-load-more {
  display: flex;
  flex: none;
  justify-content: center;
  align-items: center;
  padding: var(--sc-space-3);
  color: var(--sc-on-surface-hint);
  font-size: var(--sc-font-xs);
}
</style>
