/** * 便签工作台：随手速记，打开即写。 * 默认纯文本，按需切换富文本（HTML）或
Markdown；仅置顶与目录可见，其余兼容字段原样透传。 */
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScDrawer from "@/components/ScDrawer.vue";
import ScIcon from "@/components/ScIcon.vue";
import ScInputGroup from "@/components/ScInputGroup.vue";
import ScPage from "@/components/ScPage.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
    textRead,
    textWrite,
    noteCatDelete,
    noteCatList,
    noteCatSave,
    noteDelete,
    noteGet,
    noteList,
    noteSave,
    noteSync,
    getSetting,
    setSetting,
} from "@/api";
import { usePageToast } from "@/composables/useToast";
import { t } from "@/i18n";
import { NOTE_TYPE } from "@/enums";
import { errorText } from "@/utils/format";
import MarkdownEditor from "./MarkdownEditor.vue";
import NoteListPanel from "./NoteListPanel.vue";
import PlainTextEditor from "./PlainTextEditor.vue";
import RichTextEditor from "./RichTextEditor.vue";

const SAVE_STATE = {
    saved: "common.state.saved",
    unsaved: "app.notes.unsaved",
    saving: "common.state.saving",
};

const PALETTE = [
    "#6BA8A0",
    "#D4A574",
    "#94B98A",
    "#7D9BB8",
    "#A79BC4",
    "#C99996",
];
const VIEW_MODE_KEY = "notes.onlyPinned";
const LIST_EXPANDED_KEY = "notes.listExpanded";
const NARROW_QUERY = "(max-width: 760px)";
const ADD_MENU_ITEMS = [
    { key: NOTE_TYPE.TEXT, labelKey: "app.notes.typeText" },
    { key: NOTE_TYPE.HTML, labelKey: "app.notes.typeHtml" },
    { key: NOTE_TYPE.MARKDOWN, labelKey: "app.notes.typeMarkdown" },
];

const notes = ref([]);
const cats = ref([]);
const keyword = ref("");
const loading = ref(false);
const error = ref("");
const current = ref(null);
const title = ref("");
const content = ref("");
const types = ref(NOTE_TYPE.TEXT);
const catId = ref("0");
const pinned = ref(false);
const onlyPinned = ref(false);
const saveState = ref("");
const pendingDelete = ref(null);
const pendingCatDelete = ref(null);
const folderDialog = ref("");
const folderName = ref("");
const folderColor = ref("");
const folderTarget = ref(null);
const folderAssign = ref(false);
const syncing = ref(false);
const notice = ref("");
const listExpanded = ref(true);
const listDrawerOpen = ref(false);
const isNarrow = ref(false);
usePageToast({ error, notice });

let saveTimer = null;
let saving = false;
let narrowQuery = null;

const visibleNotes = computed(() =>
    notes.value.filter(
        (note) => !note.archived && (!onlyPinned.value || note.pinned),
    ),
);

function catColor(id) {
    return (
        cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))
            ?.color || ""
    );
}

function catName(id) {
    return (
        cats.value.find((cat) => String(cat.nasId) === String(id ?? "0"))
            ?.name || ""
    );
}

/** HTML 转纯文本，用于标题、字数统计与格式切换。 */
function htmlToPlainText(value) {
    const div = document.createElement("div");
    div.innerHTML = value ?? "";
    return (div.textContent || div.innerText || "").replace(/\u00a0/g, " ");
}

const plainContent = computed(() =>
    types.value === NOTE_TYPE.HTML
        ? htmlToPlainText(content.value)
        : content.value,
);

const charCount = computed(() => plainContent.value.length);
const lineCount = computed(() =>
    plainContent.value ? plainContent.value.split("\n").length : 1,
);
const dirty = computed(
    () =>
        saveState.value === SAVE_STATE.unsaved ||
        saveState.value === SAVE_STATE.saving,
);

function displayTitle(note) {
    return note.title || t("app.notes.untitled");
}

function normalizeNoteType(value) {
    const type = Number(value);
    return type === NOTE_TYPE.HTML || type === NOTE_TYPE.MARKDOWN
        ? type
        : NOTE_TYPE.TEXT;
}

/** 标题留空时由正文首行自动回填，满足服务端必填约束。 */
function deriveTitle() {
    const first = plainContent.value
        .replace(/\r/g, "")
        .split("\n")
        .map((line) => line.trim())
        .find(Boolean);
    title.value =
        Array.from(first || "")
            .slice(0, 256)
            .join("") || t("app.notes.untitled");
}

function onContentUpdate(value) {
    content.value = value;
    markDirty();
}

function applyDetail(detail) {
    current.value = detail;
    title.value = detail.title;
    content.value = detail.content;
    types.value = normalizeNoteType(detail.types);
    catId.value = String(detail.catId ?? "0");
    pinned.value = Boolean(detail.pinned);
    saveState.value = "";
}

async function loadCats() {
    try {
        cats.value = await noteCatList();
    } catch (e) {
        error.value = errorText(e);
        cats.value = [];
    }
}

async function load(keepId = "") {
    loading.value = true;
    error.value = "";

    try {
        notes.value = await noteList(keyword.value.trim());
    } catch (e) {
        error.value = errorText(e);
        notes.value = [];
    } finally {
        loading.value = false;
    }

    if (keepId) {
        const matched = notes.value.find((item) => item.id === keepId);
        if (matched) {
            current.value = matched;
        }
    }
}

async function selectNote(note) {
    listDrawerOpen.value = false;
    if (current.value?.id === note.id) return;
    await flushSave();
    try {
        const detail = await noteGet(note.id);
        if (!detail) {
            error.value = t("app.notes.notFound");
            await load();
            return;
        }
        applyDetail(detail);
        error.value = "";
    } catch (e) {
        error.value = errorText(e);
    }
}

async function createNote(type = NOTE_TYPE.TEXT) {
    await flushSave();
    try {
        const saved = await noteSave({
            title: "",
            content: "",
            types: normalizeNoteType(type),
        });
        await load(saved.id);
        applyDetail(saved);
        saveState.value = SAVE_STATE.saved;
    } catch (e) {
        error.value = errorText(e);
    }
}

function markDirty() {
    if (!current.value) return;
    saveState.value = SAVE_STATE.unsaved;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(saveNow, 800);
}

async function saveNow() {
    if (saveTimer) {
        clearTimeout(saveTimer);
        saveTimer = null;
    }
    if (!current.value || saving) return;

    saving = true;
    saveState.value = SAVE_STATE.saving;
    if (!title.value.trim()) deriveTitle();

    try {
        const saved = await noteSave({
            id: current.value.id,
            types: normalizeNoteType(types.value),
            title: title.value,
            content: content.value,
            catId: catId.value,
            pinned: pinned.value,
            // 以下兼容字段只从原记录透传，界面不暴露编辑入口
            folder: current.value.folder,
            source: current.value.source,
            color: current.value.color,
            reminderTime: current.value.reminderTime,
            sourceId: current.value.sourceId,
            priority: current.value.priority,
            archived: current.value.archived,
        });
        current.value = {
            ...current.value,
            ...saved,
            title: title.value,
            content: content.value,
        };
        saveState.value = SAVE_STATE.saved;
        error.value = "";
        await load(saved.id);
    } catch (e) {
        saveState.value = SAVE_STATE.unsaved;
        error.value = errorText(e);
    } finally {
        saving = false;
    }
}

async function flushSave() {
    if (dirty.value) await saveNow();
}

function requestDelete(note) {
    pendingDelete.value = note;
}

async function confirmDelete() {
    const note = pendingDelete.value;
    if (!note) return;
    try {
        await noteDelete([note.id]);
        pendingDelete.value = null;
        if (current.value?.id === note.id) {
            current.value = null;
            title.value = "";
            content.value = "";
            saveState.value = "";
        }
        await load();
    } catch (e) {
        error.value = errorText(e);
    }
}

function search() {
    load(current.value?.id ?? "");
}

const headerMenu = computed(() => [
    {
        key: "viewAll",
        labelKey: "app.notes.viewAll",
        selected: !onlyPinned.value,
    },
    {
        key: "viewPinned",
        labelKey: "app.notes.viewPinned",
        selected: onlyPinned.value,
    },
    {
        key: "toggleList",
        labelKey: isNarrow.value
            ? "app.notes.noteList"
            : listExpanded.value
              ? "app.notes.hideList"
              : "app.notes.showList",
    },
    { key: "manageFolders", labelKey: "app.notes.manageFolders" },
    { key: "divider", divider: true },
    {
        key: "sync",
        labelKey: "common.action.sync",
        disabled: syncing.value || loading.value,
    },
    { key: "divider", divider: true },
    { key: "exportFile", labelKey: "app.notes.exportFile" },
    { key: "importFile", labelKey: "common.action.importFile" },
]);

async function setViewMode(pinnedOnly) {
    onlyPinned.value = pinnedOnly;
    try {
        await setSetting(VIEW_MODE_KEY, pinnedOnly ? "1" : "0");
    } catch (e) {
        error.value = errorText(e);
    }
}

function onListToggle() {
    if (isNarrow.value) {
        listDrawerOpen.value = true;
        return;
    }
    listExpanded.value = !listExpanded.value;
    setSetting(LIST_EXPANDED_KEY, listExpanded.value ? "1" : "0").catch((e) => {
        error.value = errorText(e);
    });
}

function onNarrowChange(event) {
    isNarrow.value = event.matches;
    if (!event.matches) {
        listDrawerOpen.value = false;
    }
}

function onHeaderMenu(key) {
    if (key === "viewAll") setViewMode(false);
    else if (key === "viewPinned") setViewMode(true);
    else if (key === "toggleList") onListToggle();
    else if (key === "manageFolders") openFolderDialog(true);
    else if (key === "sync") syncRemote();
    else if (key === "importFile") importJson();
    else if (key === "exportFile") exportNotes();
}

function onEditorMenu(key) {
    if (key === "pinned" && current.value) {
        pinned.value = !pinned.value;
        markDirty();
    } else if (key === "setFolder") {
        openFolderDialog(false);
    }
}

function openFolderDialog(manage) {
    folderName.value = catName(catId.value) || "";
    folderColor.value = catColor(catId.value);
    folderTarget.value =
        cats.value.find((cat) => String(cat.nasId) === String(catId.value)) ||
        null;
    folderAssign.value = !manage;
    folderDialog.value = manage ? "manage" : "set";
}

function selectFolderCat(cat) {
    folderName.value = cat.name;
    folderColor.value = cat.color || "";
    folderTarget.value = cat;
}

async function saveFolder() {
    const name = folderName.value.trim();
    if (!name) {
        error.value = t("app.notes.folderName");
        return;
    }
    const matched = cats.value.find((cat) => cat.name === name);
    // 目录名唯一：设置目录时手输已有名称直接吸附到原目录并沿用其颜色，不新建同名不同色目录
    if (
        folderAssign.value &&
        matched &&
        String(matched.id) !== String(folderTarget.value?.id ?? "")
    ) {
        try {
            catId.value = String(matched.nasId);
            await saveNow();
            folderDialog.value = "";
        } catch (e) {
            error.value = errorText(e);
        }
        return;
    }
    if (matched && String(matched.id) !== String(folderTarget.value?.id ?? "")) {
        error.value = t("app.notes.folderNameDuplicate");
        return;
    }
    try {
        const saved = await noteCatSave({
            id: folderTarget.value?.id,
            name,
            color: folderColor.value,
            od: folderTarget.value?.od ?? cats.value.length,
        });
        if (folderAssign.value && current.value) {
            catId.value = String(saved.nasId);
            await saveNow();
        }
        await loadCats();
        await load(current.value?.id ?? "");
        if (folderAssign.value) folderDialog.value = "";
        else {
            folderTarget.value = saved;
            folderName.value = saved.name;
            folderColor.value = saved.color;
        }
    } catch (e) {
        error.value = errorText(e);
    }
}

async function updateCat(cat) {
    const name = String(cat.name ?? "").trim();
    if (!name) {
        error.value = t("app.notes.folderName");
        await loadCats();
        return;
    }
    if (
        cats.value.some(
            (item) =>
                item.name === name && String(item.id) !== String(cat.id),
        )
    ) {
        error.value = t("app.notes.folderNameDuplicate");
        await loadCats();
        return;
    }
    try {
        const saved = await noteCatSave({
            id: cat.id,
            name,
            color: cat.color,
            od: cat.od,
        });
        cat.name = saved.name;
        cat.color = saved.color;
    } catch (e) {
        error.value = errorText(e);
        await loadCats();
    }
}

function requestCatDelete(cat) {
    pendingCatDelete.value = cat;
}

async function confirmCatDelete() {
    const cat = pendingCatDelete.value;
    if (!cat) return;
    try {
        await noteCatDelete(cat.id);
        pendingCatDelete.value = null;
        if (String(catId.value) === String(cat.nasId)) {
            catId.value = "0";
            if (current.value) await saveNow();
        }
        await loadCats();
        await load(current.value?.id ?? "");
    } catch (e) {
        error.value = errorText(e);
    }
}

const EXPORT_FILTERS = [
    { name: "JSON", extensions: ["json"] },
    { name: "Markdown", extensions: ["md"] },
    { name: "TXT", extensions: ["txt"] },
];

/** 以最终保存路径的扩展名决定导出格式，保证内容与文件名一致。 */
function resolveExportPath(path) {
    const match = /\.([^./\\]+)$/.exec(path);
    const ext = match?.[1].toLowerCase();
    if (ext === "json" || ext === "md" || ext === "markdown" || ext === "txt") {
        return { path, format: ext === "markdown" ? "md" : ext };
    }
    return { path: `${path}.json`, format: "json" };
}

function exportBody(format, rows) {
    if (format === "json") {
        return JSON.stringify(rows, null, 2);
    }
    if (format === "md") {
        return rows
            .map(
                (row) =>
                    (row.title ? `# ${row.title}\n\n` : "") +
                    (row.content || ""),
            )
            .join("\n\n---\n\n");
    }
    return rows
        .map(
            (row) =>
                (row.title ? `${row.title}\n\n` : "") + plainFromRow(row),
        )
        .join("\n\n==========\n\n");
}

async function exportNotes() {
    const chosen = visibleNotes.value;
    if (!chosen.length) {
        error.value = t("app.notes.exportEmpty");
        return;
    }
    const stamp = new Date().toISOString().slice(0, 10);
    try {
        const path = await saveFileDialog({
            defaultPath: `notes_${stamp}`,
            filters: EXPORT_FILTERS,
        });
        if (!path) {
            return;
        }
        const target = resolveExportPath(path);
        await textWrite(target.path, exportBody(target.format, chosen));
        notice.value = t("app.notes.exportResult", { count: chosen.length });
    } catch (e) {
        error.value = errorText(e);
    }
}

function plainFromRow(row) {
    return row.types === NOTE_TYPE.HTML
        ? htmlToPlainText(row.content)
        : row.content || "";
}

async function importJson() {
    try {
        const path = await openFileDialog({
            multiple: false,
            filters: [{ name: "JSON", extensions: ["json"] }],
        });
        if (typeof path !== "string" || !path) {
            return;
        }
        const file = await textRead(path);
        const list = JSON.parse(file.content || "[]");
        let count = 0;
        for (const item of Array.isArray(list) ? list : []) {
            const category =
                (item.catId != null
                    ? cats.value.find(
                          (cat) =>
                              String(cat.nasId) === String(item.catId) ||
                              String(cat.id) === String(item.catId),
                      )
                    : null) || cats.value.find((cat) => cat.name === item.folder);
            await noteSave({
                types: normalizeNoteType(item.types ?? NOTE_TYPE.TEXT),
                title: String(item.title ?? ""),
                content: String(item.content ?? ""),
                catId: category ? String(category.nasId) : "0",
                source: String(item.source ?? item.sourceApp ?? ""),
                sourceId: item.sourceId ?? "",
                pinned: Boolean(item.pinned),
            });
            count += 1;
        }
        notice.value = t("app.notes.importResult", { count });
        await load();
    } catch (e) {
        error.value = errorText(e);
    }
}

/** 手动与远端同步：先上传本地较新目录与便签，再拉取远端较新数据。 */
async function syncRemote() {
    if (syncing.value) return;
    await flushSave();
    syncing.value = true;
    error.value = "";
    notice.value = "";
    try {
        const result = await noteSync();
        notice.value = t("common.message.syncResult", {
            upload: result.uploaded,
            download: result.downloaded,
            failed: result.failed,
        });
        await loadCats();
        const keepId = current.value?.id ?? "";
        await load(keepId);
        if (keepId) {
            const detail = await noteGet(keepId);
            if (detail) applyDetail(detail);
        }
    } catch (e) {
        error.value = errorText(e);
    } finally {
        syncing.value = false;
    }
}

onMounted(async () => {
    if (typeof window.matchMedia === "function") {
        narrowQuery = window.matchMedia(NARROW_QUERY);
        isNarrow.value = narrowQuery.matches;
        narrowQuery.addEventListener?.("change", onNarrowChange);
    }
    await Promise.all([
        load(),
        loadCats(),
        getSetting(VIEW_MODE_KEY)
            .then((value) => {
                onlyPinned.value = value === "1";
            })
            .catch(() => {}),
        getSetting(LIST_EXPANDED_KEY)
            .then((value) => {
                listExpanded.value = value !== "0";
            })
            .catch(() => {}),
    ]);
    if (visibleNotes.value.length > 0) {
        await selectNote(visibleNotes.value[0]);
    }
});

onBeforeUnmount(() => {
    narrowQuery?.removeEventListener?.("change", onNarrowChange);
    if (saveTimer) {
        clearTimeout(saveTimer);
        saveTimer = null;
    }
    if (dirty.value) saveNow();
});
</script>

<template>
    <ScPage
        layout="fill"
        :title="$t('menu.app.notes')"
        :description="$t('app.notes.description')"
    >
        <template #actions>
            <ScInputGroup>
                <input
                    v-model="keyword"
                    class="input"
                    type="search"
                    :placeholder="$t('app.notes.searchPlaceholder')"
                    @keyup.enter="search"
                />
                <ScButton :disabled="loading" @click="search">{{
                    $t("common.action.search")
                }}</ScButton>
            </ScInputGroup>
            <ScPopupMenu
                :items="ADD_MENU_ITEMS"
                align="end"
                @select="createNote"
            >
                <template #trigger="{ bind }">
                    <ScButton
                        icon
                        :title="$t('app.notes.create')"
                        :aria-label="$t('app.notes.create')"
                        v-bind="bind"
                    >
                        <ScIcon name="add" />
                    </ScButton>
                </template>
            </ScPopupMenu>
            <ScPopupMenu
                :items="headerMenu"
                align="end"
                @select="onHeaderMenu"
            />
        </template>

        <div
            class="note-layout"
            tabindex="-1"
            @keydown.ctrl.s.prevent="saveNow"
            @keydown.ctrl.n.prevent="createNote"
        >
            <NoteListPanel
                v-if="!isNarrow && listExpanded"
                class="note-list-panel"
                :notes="visibleNotes"
                :cats="cats"
                :current-id="current?.id ?? ''"
                :loading="loading"
                @select="selectNote"
                @delete="requestDelete"
            />

            <section v-if="current" class="note-editor">
                <div class="note-bar">
                    <ScInputGroup class="note-title-group">
                        <ScButton
                            icon
                            :title="
                                $t(
                                    pinned
                                        ? 'app.notes.unpinned'
                                        : 'app.notes.pinned',
                                )
                            "
                            :aria-label="
                                $t(
                                    pinned
                                        ? 'app.notes.unpinned'
                                        : 'app.notes.pinned',
                                )
                            "
                            @click="onEditorMenu('pinned')"
                        >
                            <ScIcon
                                class="note-star"
                                :class="{ active: pinned }"
                                name="push_pin"
                                :filled="pinned"
                                size="18"
                            />
                        </ScButton>
                        <input
                            v-model="title"
                            class="input note-title-input"
                            type="text"
                            :placeholder="$t('app.notes.titlePlaceholder')"
                            maxlength="256"
                            @input="markDirty"
                        />
                        <ScButton
                            :title="$t('app.notes.setFolder')"
                            :aria-label="$t('app.notes.setFolder')"
                            @click="onEditorMenu('setFolder')"
                        >
                            <ScIcon name="folder" :color="catColor(catId)" />
                            <span class="note-cat-name">{{
                                catName(catId) || $t("app.notes.folderDefault")
                            }}</span>
                        </ScButton>
                    </ScInputGroup>
                </div>
                <PlainTextEditor
                    v-if="types === NOTE_TYPE.TEXT"
                    :model-value="content"
                    :placeholder="$t('app.notes.quickCapture')"
                    @update:model-value="onContentUpdate"
                />
                <MarkdownEditor
                    v-else-if="types === NOTE_TYPE.MARKDOWN"
                    :model-value="content"
                    :placeholder="$t('app.notes.quickCapture')"
                    @update:model-value="onContentUpdate"
                />
                <RichTextEditor
                    v-else
                    :model-value="content"
                    :placeholder="$t('app.notes.quickCapture')"
                    @update:model-value="onContentUpdate"
                />
                <div class="note-status">
                    <span>{{
                        $t("app.notes.stats", {
                            chars: charCount,
                            lines: lineCount,
                        })
                    }}</span>
                    <span class="note-status-right">
                        <span v-if="saveState" :class="{ dirty }">{{
                            $t(saveState)
                        }}</span>
                        <span class="note-hint">{{
                            $t("app.notes.shortcuts")
                        }}</span>
                    </span>
                </div>
            </section>

            <section v-else class="note-placeholder">
                <p>{{ $t("app.notes.placeholder") }}</p>
            </section>
        </div>

        <ScDrawer
            v-if="isNarrow"
            v-model:open="listDrawerOpen"
            :title="$t('app.notes.noteList')"
            placement="left"
            width="min(320px, 85vw)"
        >
            <NoteListPanel
                class="note-list-panel--drawer"
                :notes="visibleNotes"
                :cats="cats"
                :current-id="current?.id ?? ''"
                :loading="loading"
                @select="selectNote"
                @delete="requestDelete"
            />
        </ScDrawer>

        <ScDialog
            :open="!!pendingDelete"
            :title="$t('app.notes.deleteTitle')"
            @close="pendingDelete = null"
        >
            <p class="dialog-text">
                {{
                    $t("common.message.deleteConfirmIrreversible", {
                        name: displayTitle(pendingDelete),
                    })
                }}
            </p>
            <template #actions>
                <ScButton @click="pendingDelete = null">{{
                    $t("common.action.cancel")
                }}</ScButton>
                <ScButton type="danger" @click="confirmDelete">{{
                    $t("common.action.delete")
                }}</ScButton>
            </template>
        </ScDialog>

        <ScDialog
            :open="folderDialog === 'set'"
            :title="$t('app.notes.setFolder')"
            @close="folderDialog = ''"
        >
            <div class="folder-form">
                <label class="folder-label">{{
                    $t("app.notes.folderName")
                }}</label>
                <input
                    v-model="folderName"
                    class="input"
                    :placeholder="$t('app.notes.folderDefault')"
                />
                <div class="folder-pills">
                    <button
                        v-for="cat in cats"
                        :key="cat.id"
                        type="button"
                        class="folder-pill"
                        :class="{
                            active: String(folderTarget?.id) === String(cat.id),
                        }"
                        @click="selectFolderCat(cat)"
                    >
                        <span
                            v-if="cat.color"
                            class="folder-dot"
                            :style="{ background: cat.color }"
                        ></span>
                        {{ cat.name }}
                    </button>
                    <button
                        type="button"
                        class="folder-pill"
                        @click="
                            folderTarget = null;
                            folderName = '';
                            folderColor = '';
                        "
                    >
                        {{ $t("app.notes.folderDefault") }}
                    </button>
                </div>
                <label class="folder-label">{{
                    $t("app.notes.folderColor")
                }}</label>
                <div class="folder-palette">
                    <button
                        v-for="color in PALETTE"
                        :key="color"
                        type="button"
                        class="folder-swatch"
                        :class="{ active: folderColor === color }"
                        :style="{ background: color }"
                        @click="
                            folderColor = folderColor === color ? '' : color
                        "
                    ></button>
                    <button
                        type="button"
                        class="folder-swatch clear"
                        @click="folderColor = ''"
                    >
                        —
                    </button>
                </div>
                <p class="folder-hint">{{ $t("app.notes.folderColorHint") }}</p>
            </div>
            <template #actions>
                <ScButton @click="folderDialog = ''">{{
                    $t("common.action.cancel")
                }}</ScButton>
                <ScButton type="primary" @click="saveFolder">{{
                    $t("common.action.save")
                }}</ScButton>
            </template>
        </ScDialog>

        <ScDialog
            :open="folderDialog === 'manage'"
            :title="$t('app.notes.manageFolders')"
            @close="folderDialog = ''"
        >
            <div class="folder-form">
                <div v-for="cat in cats" :key="cat.id" class="folder-row">
                    <span
                        class="folder-dot"
                        :style="{
                            background: cat.color || 'var(--sc-outline)',
                        }"
                    ></span>
                    <input
                        v-model="cat.name"
                        class="input"
                        @change="updateCat(cat)"
                    />
                    <select
                        v-model="cat.color"
                        class="input folder-color-select"
                        @change="updateCat(cat)"
                    >
                        <option value="">
                            {{ $t("app.notes.folderColor") }}
                        </option>
                        <option
                            v-for="color in PALETTE"
                            :key="color"
                            :value="color"
                        >
                            {{ color }}
                        </option>
                    </select>
                    <ScButton type="danger" icon @click="requestCatDelete(cat)"
                        >×</ScButton
                    >
                </div>
                <p v-if="!cats.length" class="folder-hint">
                    {{ $t("app.notes.folderDefault") }}
                </p>
                <p class="folder-hint">
                    {{ $t("app.notes.folderOnlineOnly") }}
                </p>
            </div>
            <template #actions>
                <ScButton @click="folderDialog = ''">{{
                    $t("common.action.done")
                }}</ScButton>
            </template>
        </ScDialog>

        <ScDialog
            :open="!!pendingCatDelete"
            :title="$t('app.notes.folderDelete')"
            @close="pendingCatDelete = null"
        >
            <p class="dialog-text">
                {{
                    $t("app.notes.folderDeleteConfirm", {
                        name: pendingCatDelete?.name,
                    })
                }}
            </p>
            <template #actions>
                <ScButton @click="pendingCatDelete = null">{{
                    $t("common.action.cancel")
                }}</ScButton>
                <ScButton type="danger" @click="confirmCatDelete">{{
                    $t("common.action.delete")
                }}</ScButton>
            </template>
        </ScDialog>
    </ScPage>
</template>

<style scoped>
.note-layout {
    display: flex;
    flex: 1;
    gap: 12px;
    min-height: 0;
    outline: none;
}

/* 列表栏弹性限宽，始终为编辑区留出主要空间；极窄屏改由 ScDrawer 承载。 */
.note-list-panel {
    width: clamp(240px, 26%, 320px);
    flex: none;
}

:deep(.sc-drawer__body) {
    padding: 0;
    overflow: hidden;
}

.note-list-panel--drawer {
    flex: 1;
    min-height: 0;
    width: 100%;
    border: 0;
    border-radius: 0;
}

@media (max-width: 1000px) {
    .note-layout {
        gap: 8px;
    }

    .note-list-panel {
        width: clamp(200px, 28%, 260px);
    }
}

.note-star {
    color: var(--sc-on-surface-hint);
}

.note-star.active {
    color: #d4a574;
}

.note-editor {
    display: flex;
    flex: 1;
    min-width: 0;
    flex-direction: column;
    border: 1px solid var(--sc-outline);
    border-radius: 8px;
    background: var(--sc-surface);
    overflow: hidden;
}

.note-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--sc-outline);
}

.note-title-group {
    flex: 1;
    width: 0;
}

.note-title-group > .input {
    flex: 1;
    width: 0;
}

.note-title-group > :deep(.sc-button--icon) {
    height: 32px;
    min-height: 32px;
}

.note-cat-name {
    max-width: 88px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}

.note-status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 16px;
    border-top: 1px solid var(--sc-outline);
    font-size: 12px;
    color: var(--sc-on-surface-hint);
}

.note-status-right {
    display: flex;
    align-items: center;
    gap: 12px;
}

.note-status .dirty {
    color: var(--notice-text);
}

.note-hint {
    color: var(--sc-on-surface-hint);
}

.note-placeholder {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    border: 1px dashed var(--sc-outline);
    border-radius: 8px;
    color: var(--sc-on-surface-hint);
    font-size: 13px;
}

.dialog-text {
    margin: 0 0 16px;
    font-size: 13px;
    color: var(--sc-on-surface-hint);
    word-break: break-all;
}

.folder-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
}

.folder-label {
    font-size: 12px;
    color: var(--sc-on-surface-hint);
}

.folder-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
}

.folder-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border: 1px solid var(--sc-outline);
    border-radius: 6px;
    background: transparent;
    color: var(--sc-on-surface);
    font-size: 12px;
    cursor: pointer;
}

.folder-pill.active {
    border-color: var(--sc-primary);
    background: var(--sc-primary-soft);
}

.folder-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex: none;
}

.folder-palette {
    display: flex;
    gap: 8px;
}

.folder-swatch {
    width: 24px;
    height: 24px;
    border: 2px solid transparent;
    border-radius: 50%;
    cursor: pointer;
}

.folder-swatch.active {
    border-color: var(--sc-on-surface);
}

.folder-swatch.clear {
    border: 1px solid var(--sc-outline);
    background: transparent;
    color: var(--sc-on-surface-hint);
}

.folder-hint {
    margin: 0;
    font-size: 11px;
    color: var(--sc-on-surface-hint);
}

.folder-row {
    display: flex;
    align-items: center;
    gap: 8px;
}

.folder-color-select {
    width: 116px;
}
</style>
