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
        // 移动端列表滚动容器是布局里的 .view，以其为根才能按 rootMargin 提前触发
        root: sentinel.value.closest(".view") ?? null,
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
