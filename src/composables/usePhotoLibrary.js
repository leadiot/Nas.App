/**
 * 相册共享逻辑层（无界面代码）：分组 / 图片分页、缩略图 URL 缓存、
 * 私密空间兜底过滤、选择态与删除后本地隐藏。
 *
 * 双端页面各自持有实例，只复用数据与请求口径，不共用任何 .vue 界面。
 */
import { computed, reactive } from "vue";
import {
  photoAllImages,
  photoGroupImages,
  photoGroups,
  photoSearch,
} from "@/api";
import { session } from "@/session";
import { photoFaceUrl, photoOriginalUrl, photoThumbUrl } from "@/utils/remoteUrl";

export const PHOTO_TABS = Object.freeze([
  { key: "all", labelKey: "photo.tab.all" },
  { key: "album", labelKey: "photo.tab.album" },
  { key: "tag", labelKey: "photo.tab.tag" },
  { key: "date", labelKey: "photo.tab.date" },
  { key: "location", labelKey: "photo.tab.location" },
  { key: "faceGroup", labelKey: "photo.tab.face" },
]);

const PAGE_LIMIT = 30;
const GROUP_LIMIT = 50;

function isSecretPath(path) {
  return String(path ?? "")
    .split(/[\\/]/)
    .some((segment) => segment.toLowerCase() === "secret");
}

function isVisible(item) {
  return Boolean(item?.resId) && !isSecretPath(item?.path);
}

/** 空筛选条件；新增 AI 检索字段时在此扩展，不改页面骨架。 */
export function emptyPhotoFilter() {
  return {
    cat: "",
    catId: "",
    colors: "",
    formats: "",
    ratios: "",
    fromSize: null,
    toSize: null,
    startDate: "",
    endDate: "",
    key: "",
    prop: "",
    order: "",
    // 远期 AI 检索预留字段（服务端就绪后由 photo_search 透传）
    similarTo: "",
    semanticQuery: "",
  };
}

/** 跨页跳转意图：从查看器详情面板点地点/人物时带入相册，非界面代码。 */
export const photoIntent = reactive({ location: "", locationId: "", person: false, token: 0 });

export function requestLocationFilter(location, locationId = "") {
  photoIntent.location = String(location ?? "");
  photoIntent.locationId = String(locationId ?? "");
  photoIntent.person = false;
  photoIntent.token += 1;
}

export function requestPersonGroup() {
  photoIntent.location = "";
  photoIntent.locationId = "";
  photoIntent.person = true;
  photoIntent.token += 1;
}

export function hasActiveFilter(filter) {
  return [
    "cat",
    "catId",
    "colors",
    "formats",
    "ratios",
    "startDate",
    "endDate",
    "key",
    "prop",
    "order",
    "similarTo",
    "semanticQuery",
  ].some((key) => String(filter[key] ?? "").trim() !== "") ||
    filter.fromSize != null ||
    filter.toSize != null;
}

export function usePhotoLibrary() {
  const state = reactive({
    tab: "all",
    groups: [],
    groupPage: 1,
    groupTotalPages: 1,
    groupLoading: false,
    groupKeyword: "",
    // 当前进入的分组卡片；为空表示展示分组卡片列表
    activeGroup: null,
    photos: [],
    photoPage: 1,
    photoTotalPages: 1,
    photoTotal: 0,
    photoLoading: false,
    keyword: "",
    filter: emptyPhotoFilter(),
    filterApplied: false,
    selectMode: false,
    selected: new Set(),
    hidden: new Set(),
    error: "",
  });

  const urlCache = new Map();
  const requestSeq = { groups: 0, photos: 0 };

  const inGroup = computed(() => state.activeGroup !== null && state.tab !== "all");
  const showingGroups = computed(() => state.tab !== "all" && !inGroup.value);
  /** 只有照片网格允许选择；分组卡片列表是纯浏览态，无选择入口与底栏。 */
  const canSelect = computed(() => !showingGroups.value);
  const selectedIds = computed(() => [...state.selected]);
  const hasMoreGroups = computed(() => state.groupPage < state.groupTotalPages);
  const hasMorePhotos = computed(() => state.photoPage < state.photoTotalPages);
  const isProcessing = (item) => Boolean(item?.handle) && item.handle !== 4;
  const isFailed = (item) => Boolean(item?.handle) && item.handle === 4 && item.result > 2;

  function groupLabel(row) {
    return row?.namec || row?.name || row?.date || row?.title || "";
  }

  function groupFallback(row) {
    if (state.tab === "date") {
      return row?.date || groupLabel(row);
    }
    return groupLabel(row);
  }

  /** 缩略图地址缓存（按 host + resId 隔离，切换服务器不串用）。 */
  function thumbUrl(resId) {
    const id = String(resId ?? "");
    if (!id) {
      return "";
    }
    const key = `${session.info?.host ?? ""}|${id}`;
    if (!urlCache.has(key)) {
      urlCache.set(key, photoThumbUrl(session.info?.host, id));
    }
    return urlCache.get(key);
  }

  /** 查看器原图 / 缩略图 404 回退地址（Df，支持 Range 流式输出）。 */
  function fallbackUrl(resId) {
    return photoOriginalUrl(session.info?.host, resId);
  }

  function clearHidden() {
    state.hidden.clear();
  }

  async function loadGroups(reset = false) {
    if (state.tab === "all" || state.groupLoading) {
      return;
    }
    const seq = ++requestSeq.groups;
    if (reset) {
      state.groupPage = 1;
      state.groups = [];
    }
    state.groupLoading = true;
    state.error = "";
    try {
      const result = await photoGroups(state.tab, state.groupPage, GROUP_LIMIT, state.groupKeyword);
      if (seq !== requestSeq.groups) {
        return;
      }
      // 人像分组封面取 face_group.face_id 指向的人脸裁剪图；地点分组封面取 cover_res_id（自动或自定义）
      const items = (result.items ?? []).map((row) => {
        const faceId = row.face_id ?? row.faceId;
        const coverResId = row.cover_res_id ?? row.coverResId;
        if (state.tab === "faceGroup" && faceId) {
          return { ...row, cover: photoFaceUrl(session.info?.host, faceId) || row.cover };
        }
        if (state.tab === "location" && coverResId) {
          return { ...row, cover: photoThumbUrl(session.info?.host, coverResId) || row.cover };
        }
        return row;
      });
      state.groups = reset ? items : [...state.groups, ...items];
      state.groupTotalPages = Math.max(1, Number(result.totalPages) || 1);
    } catch (e) {
      if (seq === requestSeq.groups) {
        state.error = String(e?.message ?? e);
      }
    } finally {
      if (seq === requestSeq.groups) {
        state.groupLoading = false;
      }
    }
  }

  async function loadMoreGroups() {
    if (state.groupLoading || !hasMoreGroups.value) {
      return;
    }
    state.groupPage += 1;
    await loadGroups();
  }

  /** 拉取图片网格：全部支持搜索与智能筛选，分组内按双策略回退由 Rust 处理。 */
  async function loadPhotos(reset = false) {
    if (state.photoLoading || (state.tab !== "all" && !state.activeGroup)) {
      return;
    }
    const seq = ++requestSeq.photos;
    if (reset) {
      state.photoPage = 1;
      state.photos = [];
      state.selected.clear();
    }
    state.photoLoading = true;
    state.error = "";
    try {
      let result;
      if (state.tab === "all" || !state.activeGroup) {
        if (state.filterApplied) {
          const filter = {
            ...state.filter,
            page: state.photoPage,
            limit: PAGE_LIMIT,
          };
          if (!filter.key && state.keyword.trim()) {
            filter.key = state.keyword.trim();
          }
          result = await photoSearch(filter);
        } else {
          result = await photoAllImages(state.photoPage, PAGE_LIMIT, state.keyword.trim());
        }
      } else {
        result = await photoGroupImages(
          state.tab,
          String(state.activeGroup.id),
          groupFallback(state.activeGroup),
          state.photoPage,
          PAGE_LIMIT,
        );
      }
      if (seq !== requestSeq.photos) {
        return;
      }
      const items = (result.items ?? []).filter(isVisible).filter((item) => !state.hidden.has(String(item.resId)));
      state.photos = reset ? items : [...state.photos, ...items];
      state.photoTotalPages = Math.max(1, Number(result.totalPages) || 1);
      state.photoTotal = Math.max(0, Number(result.totalItems) || 0);
    } catch (e) {
      if (seq === requestSeq.photos) {
        state.error = String(e?.message ?? e);
      }
    } finally {
      if (seq === requestSeq.photos) {
        state.photoLoading = false;
      }
    }
  }

  async function loadMorePhotos() {
    if (state.photoLoading || !hasMorePhotos.value) {
      return;
    }
    state.photoPage += 1;
    await loadPhotos();
  }

  function setTab(key) {
    if (state.tab === key) {
      return;
    }
    state.tab = key;
    state.activeGroup = null;
    state.groupKeyword = "";
    state.selected.clear();
    state.selectMode = false;
    state.error = "";
    if (key === "all") {
      state.filterApplied = false;
      loadPhotos(true);
    } else {
      loadGroups(true);
    }
  }

  function openGroup(row) {
    state.activeGroup = row;
    state.groupKeyword = "";
    state.selected.clear();
    state.selectMode = false;
    loadPhotos(true);
  }

  function backToGroups() {
    state.activeGroup = null;
    state.groupKeyword = "";
    state.selected.clear();
    state.selectMode = false;
    if (state.tab === "all") {
      loadPhotos(true);
    } else {
      loadGroups(true);
    }
  }

  function setKeyword(value) {
    state.keyword = String(value ?? "");
    if (inGroup.value) {
      // 分组内不支持服务端关键字过滤，仅全部生效
      return;
    }
    loadPhotos(true);
  }

  /** 分组卡片态按名称搜索分组，口径与照片搜索一致。 */
  function setGroupKeyword(value) {
    state.groupKeyword = String(value ?? "");
    if (showingGroups.value) {
      loadGroups(true);
    }
  }

  function applyFilter(patch) {
    state.filter = { ...emptyPhotoFilter(), ...state.filter, ...patch };
    state.filterApplied = hasActiveFilter(state.filter);
    state.activeGroup = null;
    loadPhotos(true);
  }

  function resetFilter() {
    state.filter = emptyPhotoFilter();
    state.filterApplied = false;
    loadPhotos(true);
  }

  function toggleSelectMode(enabled) {
    const next = enabled ?? !state.selectMode;
    if (next && !canSelect.value) {
      return;
    }
    state.selectMode = next;
    if (!state.selectMode) {
      state.selected.clear();
    }
  }

  function toggleSelect(resId) {
    const id = String(resId ?? "");
    if (!id) {
      return;
    }
    if (state.selected.has(id)) {
      state.selected.delete(id);
    } else {
      state.selected.add(id);
    }
  }

  function selectAll() {
    state.photos.forEach((item) => state.selected.add(String(item.resId)));
  }

  function clearSelect() {
    state.selected.clear();
  }

  /** 删除或移出后本地隐藏，避免整页重载丢失滚动位置。 */
  function hideLocal(resIds) {
    (resIds ?? []).forEach((id) => state.hidden.add(String(id)));
    state.photos = state.photos.filter((item) => !state.hidden.has(String(item.resId)));
    state.selected.clear();
    state.selectMode = false;
  }

  function refresh() {
    clearHidden();
    if (state.tab === "all" || inGroup.value) {
      loadPhotos(true);
    } else {
      loadGroups(true);
    }
  }

  return {
    state,
    urlCache,
    inGroup,
    showingGroups,
    canSelect,
    selectedIds,
    hasMoreGroups,
    hasMorePhotos,
    isProcessing,
    isFailed,
    groupLabel,
    groupFallback,
    thumbUrl,
    fallbackUrl,
    loadGroups,
    loadMoreGroups,
    loadPhotos,
    loadMorePhotos,
    setTab,
    openGroup,
    backToGroups,
    setKeyword,
    setGroupKeyword,
    applyFilter,
    resetFilter,
    toggleSelectMode,
    toggleSelect,
    selectAll,
    clearSelect,
    hideLocal,
    refresh,
  };
}
