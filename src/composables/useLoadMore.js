// 触底加载：观察列表末尾的哨兵元素，进入视口时请求下一页。
// 移动端页面都在 KeepAlive 内缓存，失活时断开观察，激活后重新观察。
import { onActivated, onBeforeUnmount, onDeactivated, onMounted, ref } from "vue";

export function useLoadMore(loadMore, canLoad) {
  const sentinel = ref(null);
  let observer = null;

  function disconnect() {
    observer?.disconnect();
    observer = null;
  }

  function connect() {
    disconnect();
    if (!sentinel.value || typeof IntersectionObserver === "undefined") {
      return;
    }

    observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting) && canLoad()) {
          loadMore();
        }
      },
      {
        // 宿主 chrome 方案后，页面滚动层是 ScPanel 的 .sc-panel__body（fill 布局），
        // 未用 ScPanel 的遗留页退回宿主 .host-body；旧 .view 容器已移除。
        // 以真实滚动容器为根才能按 rootMargin 提前触发。
        root: sentinel.value.closest(".sc-panel__body") ?? sentinel.value.closest(".host-body") ?? null,
        rootMargin: "240px 0px",
      },
    );
    observer.observe(sentinel.value);
  }

  onMounted(connect);
  onActivated(connect);
  onDeactivated(disconnect);
  onBeforeUnmount(disconnect);

  return sentinel;
}
