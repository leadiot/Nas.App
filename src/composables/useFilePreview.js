/**
 * 文件预览弹层（桌面端）的可复用逻辑层。
 *
 * 封装：弹层状态（viewer / mediaUrls / 文本加载态）、地址解析、文本内容预取、
 * 图片翻页的兄弟列表、打开/关闭、以及 Esc 关闭的全局键盘监听。
 *
 * 三处调用方（公共空间 PublicView、首页 HomeView、搜索 SearchView）对「行结构 /
 * 取址方式 / 类型判定」的差异通过 options 注入，行为保持各自不变。
 *
 * @param {Object}   options
 * @param {(row:any, kind:string)=>any[]} [options.getSiblings]  图片翻页用的兄弟行来源；缺省仅当前行
 * @param {(row:any)=>string}              [options.rowKey]       行唯一标识；缺省按本地/远端生成
 * @param {(row:any)=>string}              [options.cacheKey]     媒体地址缓存键；缺省同 rowKey，私密空间可含短票
 * @param {(row:any, kind:string)=>Promise<string>} [options.resolveUrl] 媒体地址解析；缺省远端图片走流式、
 *                                                                   音视频走下载、本地用文件路径
 * @param {(row:any)=>Promise<string>}     [options.loadTextContent] 文本内容加载；缺省远端 remoteText、
 *                                                                   本地 textRead
 * @param {(row:any)=>string}              [options.kindOf]       类型判定；缺省 normalizeKind（kind 优先，kind=0 时后缀兜底）
 * @param {(row:any)=>boolean}             [options.isRemote]     远端行判定；缺省 isRemoteRow（resType/resId 标记），
 *                                                                 远端空间的行是 FileEntry 没有这两个字段，由调用方注入
 * @param {(row:any)=>void|Promise<void>}  [options.onOpened]     成功打开后的副作用（如写入访问历史）
 * @param {(message:string)=>void}         [options.onError]      错误出口（如驱动页面 toast）
 * @returns {{
 *   viewer: import("vue").Ref, viewerImages: import("vue").ComputedRef, viewerSrc: import("vue").ComputedRef,
 *   textContent: import("vue").Ref, textName: import("vue").Ref, textLoading: import("vue").Ref,
 *   openMedia: (row:any)=>Promise<boolean>, closeViewer: ()=>void, clearUrls: ()=>void
 * }}
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { remoteDownloadUrl, remoteMediaUrl, remoteText, textRead } from "@/api";
import { errorText } from "@/utils/format";
import { mediaKind } from "@/utils/media";
import { normalizeKind } from "@/views/common/openFile";

/** 判定行是否为远端文件（resType=1 或存在 resId）。 */
export function isRemoteRow(row) {
  return Number(row?.resType ?? 0) === 1 || Boolean(row?.resId);
}

/** 生成行的唯一缓存键：远端用 resId，本地用 realPath/path/name。 */
export function rowEntryKey(row) {
  return isRemoteRow(row)
    ? `r:${row?.resId}`
    : `l:${row?.realPath || row?.path || row?.name || ""}`;
}

/** 默认媒体地址解析：远端图片走流式预览地址，音视频走下载地址；本地直接用文件路径（播放器内部 convertFileSrc）。 */
export async function defaultResolveUrl(row, kind) {
  if (isRemoteRow(row) && row.resId) {
    return kind === "image"
      ? await remoteMediaUrl(String(row.resId))
      : await remoteDownloadUrl(String(row.resId));
  }
  return String(row?.realPath || row?.path || "");
}

/** 默认文本内容加载：远端取 remoteText，本地读 textRead。 */
export async function defaultLoadText(row) {
  if (isRemoteRow(row) && row.resId) {
    return await remoteText(String(row.resId));
  }
  const file = await textRead(String(row?.realPath || row?.path));
  return file?.content ?? "";
}

export function useFilePreview(options = {}) {
  const {
    getSiblings,
    rowKey = rowEntryKey,
    cacheKey = rowKey,
    resolveUrl = defaultResolveUrl,
    loadTextContent = defaultLoadText,
    kindOf = (row) => normalizeKind(row?.kind, row?.name),
    isRemote = isRemoteRow,
    onOpened,
    onError,
  } = options;

  const mediaUrls = reactive(new Map());
  const viewer = ref(null);
  const opening = ref(false);
  const textContent = ref("");
  const textName = ref("");
  const textLoading = ref(false);

  function reportError(e) {
    if (onError) {
      onError(errorText(e));
    }
  }

  /** 媒体地址缓存键：默认按行 + 类型，私密空间由 cacheKey 注入短票以隔离重解锁后的失效票。 */
  function urlKey(row, kind) {
    return `${cacheKey(row)}:${kind}`;
  }

  async function ensureUrl(row, kind) {
    const key = urlKey(row, kind);
    if (mediaUrls.has(key)) {
      return mediaUrls.get(key);
    }
    let url = "";
    try {
      url = await resolveUrl(row, kind);
    } catch {
      url = "";
    }
    mediaUrls.set(key, url);
    return url;
  }

  const viewerImages = computed(() => {
    if (viewer.value?.kind !== "image") {
      return [];
    }
    return viewer.value.rows.map((row) => {
      const url = mediaUrls.get(urlKey(row, "image")) || "";
      if (isRemote(row)) {
        // 透传原始行全部字段（size / exifJson / location 等），供信息侧栏展示；
        // resId 优先于 id：访问历史行的 id 是历史记录编号，不能当文件编号用。
        // path 给播放器显示原图，photoPath 保留服务端虚拟路径。
        return {
          ...row,
          name: row.name,
          url,
          path: url,
          photoPath: row.path,
          id: String(row.resId ?? row.id ?? ""),
          resId: String(row.resId ?? ""),
        };
      }
      return {
        ...row,
        name: row.name,
        path: url,
        photoPath: String(row.realPath || row.path || ""),
        local: true,
      };
    });
  });

  // 音频歌单：透传同层全部音频项，并带上删除所需的本地真实路径 / 远端资源 id。
  const viewerAudios = computed(() => {
    if (viewer.value?.kind !== "audio") {
      return [];
    }
    return viewer.value.rows.map((row) => {
      const remote = isRemote(row);
      return {
        name: row.name,
        path: mediaUrls.get(urlKey(row, "audio")) || "",
        resId: remote ? String(row.resId ?? row.id ?? "") : "",
        local: !remote,
        deletePath: remote ? "" : String(row.realPath || row.path || ""),
      };
    });
  });

  const viewerSrc = computed(() => {
    const row = viewer.value?.rows[viewer.value?.index];
    if (!row) {
      return "";
    }
    return mediaUrls.get(urlKey(row, viewer.value?.kind)) || "";
  });

  async function loadText(row) {
    textLoading.value = true;
    textContent.value = "";
    textName.value = row.name;
    try {
      textContent.value = await loadTextContent(row);
    } catch (e) {
      reportError(e);
    } finally {
      textLoading.value = false;
    }
  }

  /**
   * 打开预览弹层。
   * @returns {Promise<boolean>} true=已在弹层打开；false=不支持的类型，交由调用方处理（跳转 / 系统打开等）。
   */
  async function openMedia(row) {
    const kind = kindOf(row);
    if (!kind) {
      return false;
    }
    if (opening.value) {
      return true;
    }
    opening.value = true;
    try {
      if (kind === "text") {
        viewer.value = { kind, rows: [row], index: 0 };
        await loadText(row);
        if (onOpened) {
          await onOpened(row);
        }
        return true;
      }

      const fromProvider = getSiblings ? getSiblings(row, kind) : [];
      const rows = Array.isArray(fromProvider) && fromProvider.length ? fromProvider : [row];
      await Promise.all(rows.map((item) => ensureUrl(item, kind)));
      const key = rowKey(row);
      const index = Math.max(0, rows.findIndex((item) => rowKey(item) === key));
      viewer.value = { kind, rows, index };
      if (onOpened) {
        await onOpened(row);
      }
      return true;
    } catch (e) {
      reportError(e);
      viewer.value = null;
      return false;
    } finally {
      opening.value = false;
    }
  }

  function closeViewer() {
    viewer.value = null;
    textContent.value = "";
    textName.value = "";
    textLoading.value = false;
  }

  /** 锁屏 / 重新解锁时清空含旧短票的媒体地址缓存。 */
  function clearUrls() {
    mediaUrls.clear();
  }

  function onKeydown(event) {
    if (event.key === "Escape" && viewer.value) {
      closeViewer();
    }
  }

  onMounted(() => {
    document.addEventListener("keydown", onKeydown);
  });

  onBeforeUnmount(() => {
    document.removeEventListener("keydown", onKeydown);
  });

  return {
    viewer,
    viewerImages,
    viewerAudios,
    viewerSrc,
    textContent,
    textName,
    textLoading,
    openMedia,
    closeViewer,
    clearUrls,
  };
}

// mediaKind 作为 re-export 便于调用方在 kindOf / getSiblings 中复用，kind 优先、kind=0 时后缀兜底。
export { mediaKind };
