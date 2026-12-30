<!-- 联系人：对应 Nas.Android AppContactsActivity / Info / Edit。 -->
<script setup>
import ScButton from "@/components/ScButton.vue";
import ScSelect from "@/components/ScSelect.vue";
import { computed, onDeactivated, onMounted, onActivated, ref } from "vue";
import ScIcon from "@/components/ScIcon.vue";
import ScCard from "@/components/ScCard.vue";
import ScFab from "@/components/ScFab.vue";
import ScList from "@/components/ScList.vue";
import ScListItem from "@/components/ScListItem.vue";
import ScPage from "@/components/ScPage.vue";
import ScDialog from "@/components/ScDialog.vue";
import ScFullscreenDialog from "@/components/ScFullscreenDialog.vue";
import ScPanel from "@/components/ScPanel.vue";
import ScPopupMenu from "@/components/ScPopupMenu.vue";
import { browserOpen } from "@/api";
import {
  CONTACT_FIELD_GROUPS as FIELD_GROUPS,
  contactEntries as fieldEntries,
  contactForm,
  contactPrimaryPhone as primaryPhone,
  useContacts,
} from "@/composables/useContacts";
import { t } from "@/i18n";
import { errorText } from "@/utils/format";
import { useBackHandler } from "@/composables/useBackHandler";
import "../app.css";

const baseGroups = FIELD_GROUPS.slice(0, 3);
const moreGroups = FIELD_GROUPS.slice(3);
const { rows, selected, busy, error, notice, load, sync, save: saveContact, remove, systemImport, importFile: importContact, systemExport, exportFile } = useContacts();
const selectMode = ref(false);
const detail = ref(null);
const editor = ref(false);
const active = ref(false);
const moreExpanded = ref(false);
const dialog = ref(null);
const fileInput = ref(null);
const form = ref({});
const original = ref("");
const deleteTarget = ref(null);

// 系统返回键：确认框 / 详情 / 编辑器的关闭由 ScDialog、ScFullscreenDialog 的
// :back 内聚接管（编辑器复用 requestCloseEditor 保留未保存确认），这里只管多选模式。
useBackHandler(selectMode, exitSelect);

const menuItems = computed(() => {
  if (selectMode.value) {
    return [
      { key: "selectAll", labelKey: "common.action.selectAll" },
      { key: "invert", labelKey: "common.action.invertSelection" },
      { key: "exitSelect", labelKey: "common.action.exitSelect" },
      { key: "divider3", divider: true },
      { key: "exportSystem", labelKey: "app.contacts.exportSystem" },
      { key: "exportFile", labelKey: "common.action.exportFile" },
    ];
  }
  return [
    { key: "sync", labelKey: "common.action.sync" },
    { key: "select", labelKey: "common.action.select" },
    { key: "divider2", divider: true },
    { key: "importSystem", labelKey: "app.contacts.importSystem" },
    { key: "importFile", labelKey: "common.action.importFile" },
  ];
});

// 三种阻断式确认框共用一个 ScDialog，按 dialog 值切标题 / 提示 / 操作。
const dialogTitle = computed(() => {
  if (dialog.value === "delete") return t("common.action.delete");
  if (dialog.value === "systemImport") return t("app.contacts.importSystem");
  if (dialog.value === "discard") return t("app.base.unsavedTitle");
  return "";
});
const dialogHint = computed(() => {
  const keys = {
    delete: "app.contacts.deleteConfirm",
    discard: "app.base.unsavedConfirm",
    systemImport: "app.contacts.importSystemConfirm",
  };
  return keys[dialog.value] ? t(keys[dialog.value]) : "";
});

function text(value) {
  return value === null || value === undefined ? "" : String(value);
}

function typeLabel(group, type) {
  const found = group.types.find(([value]) => value === type);
  return found ? t(found[1]) : type || group.defaultType;
}

function hasMoreData(row) {
  return ["company", "title", "department", "nickname", "website", "note"].some((key) => text(row?.[key]).trim())
    || moreGroups.some((group) => fieldEntries(row, group).length > 0);
}

function openCreate() {
  form.value = contactForm();
  original.value = JSON.stringify(form.value);
  detail.value = null;
  moreExpanded.value = false;
  editor.value = true;
}

function openEdit(row) {
  if (!row) {
    return;
  }
  form.value = contactForm(row);
  original.value = JSON.stringify(form.value);
  moreExpanded.value = hasMoreData(row);
  detail.value = row;
  editor.value = true;
}

function addField(group) {
  form.value[group.key].push({ value: "", type: group.defaultType });
}

function removeField(group, index) {
  form.value[group.key].splice(index, 1);
}

async function save() {
  const result = await saveContact(form.value);
  if (!result) return;
  editor.value = false;
  detail.value = result.editing ? result.saved : null;
}

function requestCloseEditor() {
  if (JSON.stringify(form.value) !== original.value) {
    dialog.value = "discard";
    return;
  }
  editor.value = false;
}

function requestDelete(row) {
  deleteTarget.value = row;
  dialog.value = "delete";
}

async function confirmDelete() {
  if (!deleteTarget.value) return;
  await remove([deleteTarget.value.id]);
  deleteTarget.value = null;
  detail.value = null;
  dialog.value = null;
}

function toggleSelect(row) {
  const index = selected.value.indexOf(row.id);
  if (index >= 0) {
    selected.value.splice(index, 1);
  } else {
    selected.value.push(row.id);
  }
}

function selectAll() {
  selected.value = rows.value.map((row) => row.id);
}

function invertSelection() {
  selected.value = rows.value.filter((row) => !selected.value.includes(row.id)).map((row) => row.id);
}

function exitSelect() {
  selectMode.value = false;
  selected.value = [];
}

function requestSystemImport() {
  if (!busy.value) dialog.value = "systemImport";
}

async function confirmSystemImport() {
  dialog.value = null;
  await systemImport();
}

function exportSystem() {
  systemExport().then(() => { selectMode.value = false; });
}

async function importFile(event) {
  const file = event.target.files?.[0];
  await importContact(file);
  event.target.value = "";
}

function exportVcf() {
  exportFile();
  selectMode.value = false;
}

function fieldHref(group, value) {
  return group.prefix ? `${group.prefix}${encodeURIComponent(value)}` : null;
}

function websiteHref(value) {
  const website = text(value).trim();
  return /^https?:\/\//i.test(website) ? website : `https://${website}`;
}

async function openWebsite(value) {
  try {
    await browserOpen(websiteHref(value));
  } catch (e) {
    error.value = errorText(e);
  }
}

const staticSections = computed(() => {
  const row = detail.value;
  if (!row) return [];
  return [
    {
      key: "company",
      title: t("app.contacts.organization"),
      rows: [
        { icon: "article", label: t("app.contacts.company"), value: row.company },
        { icon: "description", label: t("app.contacts.jobTitle"), value: row.title },
        { icon: "group", label: t("app.contacts.department"), value: row.department },
      ],
    },
    {
      key: "personal",
      title: t("app.contacts.personal"),
      rows: [
        { icon: "contacts", label: t("app.contacts.nickname"), value: row.nickname },
        { icon: "globe", label: t("app.contacts.website"), value: row.website, website: true },
        { icon: "description", label: t("app.contacts.note"), value: row.note, multiline: true },
      ],
    },
  ].map((section) => ({ ...section, rows: section.rows.filter((item) => text(item.value).trim()) }))
    .filter((section) => section.rows.length);
});

function onMenu(key) {
  if (key === "sync") sync();
  else if (key === "importSystem") requestSystemImport();
  else if (key === "importFile") fileInput.value?.click();
  else if (key === "select") selectMode.value = true;
  else if (key === "selectAll") selectAll();
  else if (key === "invert") invertSelection();
  else if (key === "exit") exitSelect();
  else if (key === "exportSystem") exportSystem();
  else if (key === "exportFile") exportVcf();
}

onMounted(() => {
  active.value = true;
  load();
});
onActivated(() => {
  if (active.value) {
    return;
  }
  active.value = true;
  load();
});
onDeactivated(() => {
  active.value = false;
});
</script>

<template>
  <ScPage :title="$t('menu.app.contacts')" :back="true" layout="fill">
    <template #actions>
      <template v-if="active && !editor && !detail">
        <ScPopupMenu :items="menuItems" align="end" @select="onMenu" />
      </template>
    </template>

    <ScPanel surface>
      <ScList :empty="!rows.length">
        <ScListItem v-for="row in rows" :key="row.id" :arrow="false"
          @click="selectMode ? toggleSelect(row) : (detail = row)">
          <template #leading>
            <input v-if="selectMode" type="checkbox" class="ap-check contacts-check"
              :checked="selected.includes(row.id)" @click.stop="toggleSelect(row)" />
          </template>
          <template #icon>
            <ScIcon name="contacts" />
          </template>
          <span class="cell-title">{{ row.name }}</span>
          <span class="cell-meta">
            <span>{{ primaryPhone(row) }}</span>
            <span v-if="row.source" class="cell-tag">{{ row.source }}</span>
          </span>
        </ScListItem>
        <template #empty>
          <button type="button" class="contacts-empty" @click="requestSystemImport">
            {{ $t("app.contacts.empty") }}
          </button>
        </template>
      </ScList>
    </ScPanel>

    <!-- 添加联系人按钮 -->
    <ScFab v-if="!selectMode && !editor && !detail" :aria-label="$t('app.contacts.add')" @click="openCreate">
      <ScIcon name="add" />
    </ScFab>

    <!-- 导入联系人按钮 -->
    <input ref="fileInput" type="file" accept=".vcf,text/vcard,text/x-vcard" hidden @change="importFile" />

    <!-- 详情弹窗 -->
    <ScFullscreenDialog :open="detail" :title='$t("app.contacts.detail")' :back="() => (detail = null)"
      body-class="contacts-detail-body">
      <div class="ap-detail-hero contacts-detail-hero">
        <span class="ap-avatar">{{ Array.from(detail.name || "?")[0].toUpperCase() }}</span>
        <span class="ap-hero-name">{{ detail.name }}</span>
        <span v-if="detail.company || detail.title" class="ap-hero-sub">
          {{ [detail.title, detail.company].filter(Boolean).join(" · ") }}
        </span>
      </div>

      <template v-for="group in FIELD_GROUPS" :key="group.key">
        <template v-if="fieldEntries(detail, group).length">
          <div class="contacts-section-title">{{ $t(group.label) }}</div>
          <ScCard bare class="contacts-detail-card">
            <template v-for="(item, index) in fieldEntries(detail, group)" :key="`${group.key}-${index}`">
              <div v-if="index" class="contacts-card-divider"></div>
              <component :is="group.prefix ? 'a' : 'div'" class="contacts-detail-row" :class="{ linked: group.prefix }"
                :href="fieldHref(group, item.value)">
                <ScIcon :name="group.icon" />
                <span class="contacts-detail-copy">
                  <span class="contacts-detail-type">{{ typeLabel(group, item.type) }}</span>
                  <span class="contacts-detail-value">{{ item.value }}</span>
                </span>
                <ScIcon v-if="group.prefix" name="chevron_right" :size="20"
                  color="var(--sc-on-surface-variant)" />
              </component>
            </template>
          </ScCard>
        </template>
      </template>

      <template v-for="section in staticSections" :key="section.key">
        <div class="contacts-section-title">{{ section.title }}</div>
        <ScCard bare class="contacts-detail-card">
          <template v-for="(item, index) in section.rows" :key="item.label">
            <div v-if="index" class="contacts-card-divider"></div>
            <component :is="item.website ? 'a' : 'div'" class="contacts-detail-row" :class="{ linked: item.website }"
              :href="item.website ? websiteHref(item.value) : null"
              @click.prevent="item.website && openWebsite(item.value)">
              <ScIcon :name="item.icon" />
              <span class="contacts-detail-copy">
                <span class="contacts-detail-type">{{ item.label }}</span>
                <span class="contacts-detail-value" :class="{ multiline: item.multiline }">{{ item.value }}</span>
              </span>
              <ScIcon v-if="item.website" name="chevron_right" :size="20"
                color="var(--sc-on-surface-variant)" />
            </component>
          </template>
        </ScCard>
      </template>
      <template #footer>
        <div class="ap-bottom-actions">
          <ScButton type="primary" block @click="openEdit(detail)">{{ $t("common.action.edit") }}</ScButton>
          <ScButton type="danger" block @click="requestDelete(detail)">{{ $t("common.action.delete") }}</ScButton>
        </div>
      </template>
    </ScFullscreenDialog>

    <!-- 编辑/添加联系人弹窗 -->
    <ScFullscreenDialog :open="editor" :title='form.id ? $t("app.contacts.edit") : $t("app.contacts.add")'
      :back="requestCloseEditor" body-class="contacts-edit-body">
      <template #actions>
        <button type="button" :aria-label="$t('common.action.save')" @click="save">
          <ScIcon name="check" />
        </button>
      </template>
      <div class="contacts-edit-avatar">
        <ScIcon name="contacts" />
      </div>
      <ScCard bare class="contacts-name-card">
        <ScIcon name="contacts" />
        <input v-model="form.name" :placeholder="$t('app.contacts.name')" maxlength="256" />
      </ScCard>

      <template v-for="group in baseGroups" :key="group.key">
        <div class="contacts-section-title">{{ $t(group.label) }}</div>
        <ScCard bare class="contacts-edit-card">
          <template v-for="(item, index) in form[group.key]" :key="index">
            <div v-if="index" class="contacts-card-divider"></div>
            <div class="contacts-field-row">
              <ScIcon :name="group.icon" />
              <ScSelect v-model="item.type" class="contacts-type-select" :aria-label="$t(group.label)">
                <option v-for="[value, label] in group.types" :key="value" :value="value">{{ $t(label) }}</option>
              </ScSelect>
              <input v-model="item.value" :placeholder="$t(group.label)" />
              <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.action.delete')"
                @click="removeField(group, index)">
                <ScIcon name="delete" />
              </button>
            </div>
          </template>
          <ScButton type="primary" variant="plain" class="contacts-add-field" @click="addField(group)">+&nbsp;
            {{
              $t("app.contacts.addField") }}</ScButton>
        </ScCard>
      </template>

      <div v-show="moreExpanded">
        <div class="contacts-section-title">{{ $t("app.contacts.organization") }}</div>
        <ScCard bare class="contacts-edit-card">
          <div class="contacts-static-input">
            <ScIcon name="work" /><input v-model="form.company" :placeholder="$t('app.contacts.company')" />
          </div>
          <div class="contacts-card-divider"></div>
          <div class="contacts-static-input">
            <ScIcon name="description" /><input v-model="form.title" :placeholder="$t('app.contacts.jobTitle')" />
          </div>
          <div class="contacts-card-divider"></div>
          <div class="contacts-static-input">
            <ScIcon name="group" /><input v-model="form.department" :placeholder="$t('app.contacts.department')" />
          </div>
        </ScCard>

        <template v-for="group in moreGroups" :key="group.key">
          <div class="contacts-section-title">{{ $t(group.label) }}</div>
          <ScCard bare class="contacts-edit-card">
            <template v-for="(item, index) in form[group.key]" :key="index">
              <div v-if="index" class="contacts-card-divider"></div>
              <div class="contacts-field-row">
                <ScIcon :name="group.icon" />
                <ScSelect v-model="item.type" class="contacts-type-select" :aria-label="$t(group.label)">
                  <option v-for="[value, label] in group.types" :key="value" :value="value">{{ $t(label) }}</option>
                </ScSelect>
                <input v-model="item.value" :placeholder="$t(group.label)" />
                <button v-if="index < form[group.key].length - 1" type="button" :aria-label="$t('common.action.delete')"
                  @click="removeField(group, index)">
                  <ScIcon name="delete" />
                </button>
              </div>
            </template>
            <ScButton type="primary" variant="plain" class="contacts-add-field" @click="addField(group)">+&nbsp; {{
              $t("app.contacts.addField") }}</ScButton>
          </ScCard>
        </template>

        <div class="contacts-section-title">{{ $t("app.contacts.personal") }}</div>
        <ScCard bare class="contacts-edit-card">
          <div class="contacts-static-input">
            <ScIcon name="contacts" /><input v-model="form.nickname" :placeholder="$t('app.contacts.nickname')" />
          </div>
          <div class="contacts-card-divider"></div>
          <div class="contacts-static-input">
            <ScIcon name="globe" /><input v-model="form.website" :placeholder="$t('app.contacts.website')"
              inputmode="url" />
          </div>
          <div class="contacts-card-divider"></div>
          <div class="contacts-static-input contacts-note-input">
            <ScIcon name="description" /><textarea v-model="form.note" :placeholder="$t('app.contacts.note')"
              rows="4"></textarea>
          </div>
        </ScCard>
      </div>

      <button type="button" class="contacts-more-toggle" @click="moreExpanded = !moreExpanded">
        {{ $t(moreExpanded ? "app.contacts.hideMore" : "app.contacts.showMore") }}
        <ScIcon name="chevron_right" :class="{ expanded: moreExpanded }" />
      </button>
    </ScFullscreenDialog>

    <!-- 确认弹窗 -->
    <ScDialog :open="!!dialog" :title="dialogTitle" @close="dialog = null">
      <p class="contacts-dialog-hint">{{ dialogHint }}</p>
      <template #actions>
        <template v-if="dialog === 'delete'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="confirmDelete">{{ $t("common.action.delete") }}</ScButton>
        </template>
        <template v-else-if="dialog === 'discard'">
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="danger" @click="dialog = null; editor = false">{{ $t("app.base.discard") }}</ScButton>
          <ScButton type="primary" @click="dialog = null; save()">{{ $t("common.action.save") }}</ScButton>
        </template>
        <template v-else>
          <ScButton @click="dialog = null">{{ $t("common.action.cancel") }}</ScButton>
          <ScButton type="primary" @click="confirmSystemImport">{{ $t("common.action.confirm") }}</ScButton>
        </template>
      </template>
    </ScDialog>
  </ScPage>
</template>

<style scoped>
/* 内容文本与等宽操作按钮沿用旧居中确认框的观感，其余外观交给 ScDialog。 */
.contacts-dialog-hint {
  margin: 0;
  line-height: 1.6;
}

:deep(.sc-dialog__actions .sc-button) {
  flex: 1;
  justify-content: center;
}

.contacts-check {
  margin-right: 8px;
}

/* 空态点击导入：ScList 内建空态提供居中骨架，这里只保留文案外观与点击热区。 */
.contacts-empty {
  border: 0;
  background: transparent;
  color: var(--sc-primary);
  font-size: 16px;
  text-align: center;
  cursor: pointer;
}

:deep(.sc-fullscreen-dialog__body.contacts-detail-body),
:deep(.sc-fullscreen-dialog__body.contacts-edit-body) {
  padding: 0 16px 24px;
}

:deep(.sc-fullscreen-dialog__body.contacts-edit-body) {
  padding-top: 12px;
}

.contacts-detail-hero {
  gap: 0;
  padding: 32px 0 12px;
}

.contacts-detail-hero .ap-avatar {
  width: 80px;
  height: 80px;
  font-size: 24px;
  font-weight: 700;
}

.contacts-detail-hero .ap-hero-name {
  margin-top: 12px;
  font-size: 20px;
  line-height: 1.25;
}

.contacts-detail-hero .ap-hero-sub {
  margin-top: 4px;
  color: var(--sc-on-surface-variant);
  font-size: 14px;
}

.contacts-section-title {
  margin: 16px 0 8px 4px;
  color: var(--sc-on-surface);
  font-size: 14px;
  font-weight: 700;
  line-height: 1.25;
}

.contacts-detail-row {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px;
  color: var(--sc-on-surface);
  text-decoration: none;
}

.contacts-detail-row.linked:active,
.contacts-field-row button:active,
.contacts-more-toggle:active {
  background: var(--hover);
}

.contacts-detail-row>svg:first-child {
  flex: none;
  width: 24px;
  height: 24px;
  margin-right: 8px;
  color: var(--sc-on-surface-variant);
}

.contacts-detail-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 0;
}

.contacts-detail-type {
  color: var(--sc-on-surface-variant);
  font-size: 12px;
  line-height: 1.3;
}

.contacts-detail-value {
  display: -webkit-box;
  overflow: hidden;
  color: var(--sc-on-surface);
  font-size: 14px;
  line-height: 1.4;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 4;
}

.contacts-detail-value.multiline {
  white-space: pre-wrap;
}

.contacts-card-divider {
  height: 1px;
  margin: 0 12px 0 56px;
  background: var(--sc-outline);
}

.contacts-edit-avatar {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 72px;
  height: 72px;
  margin: 12px auto 16px;
  border-radius: 50%;
  background: linear-gradient(135deg, var(--sc-primary-soft), var(--sc-surface));
  color: var(--sc-primary);
}

.contacts-edit-avatar svg {
  width: 40px;
  height: 40px;
}

.contacts-name-card {
  display: flex;
  align-items: center;
  padding: 12px;
}

.contacts-name-card svg {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--sc-on-surface-variant);
}

.contacts-name-card input {
  flex: 1;
  min-width: 0;
  margin-left: 8px;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 18px;
  font-weight: 700;
}

.contacts-field-row,
.contacts-static-input {
  display: flex;
  align-items: center;
  min-height: 56px;
  padding: 12px 8px 12px 12px;
}

.contacts-field-row>svg,
.contacts-static-input>svg {
  flex: none;
  width: 24px;
  height: 24px;
  color: var(--sc-on-surface-variant);
}

.contacts-type-select {
  flex: none;
  min-width: 64px;
  max-width: 92px;
  height: 28px;
  min-height: 28px;
  margin-left: 8px;
  padding: 4px 4px 4px 8px;
  border: 0;
  border-radius: 14px;
  outline: none;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-size: 12px;
  font-weight: 700;
}

.contacts-field-row input,
.contacts-static-input input,
.contacts-static-input textarea {
  flex: 1;
  min-width: 0;
  margin-left: 8px;
  padding: 0;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--sc-on-surface);
  font-size: 14px;
}

.contacts-field-row button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  margin-left: 4px;
  padding: 6px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--sc-on-surface-variant);
}

.contacts-field-row button svg {
  width: 18px;
  height: 18px;
}

.contacts-add-field {
  width: calc(100% - 24px);
  min-height: 36px;
  margin: 0 12px 12px;
  border-radius: 8px;
  font-size: 14px;
}

.contacts-static-input input::placeholder,
.contacts-static-input textarea::placeholder,
.contacts-field-row input::placeholder,
.contacts-name-card input::placeholder {
  color: var(--sc-on-surface-variant);
}

.contacts-note-input {
  align-items: flex-start;
  min-height: 96px;
}

.contacts-note-input>svg {
  margin-top: 2px;
}

.contacts-static-input textarea {
  min-height: 80px;
  resize: vertical;
  line-height: 1.5;
}

.contacts-more-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
  min-height: 40px;
  margin-top: 16px;
  border: 0;
  border-radius: 8px;
  background: var(--sc-primary-soft);
  color: var(--sc-primary);
  font-size: 14px;
  font-weight: 700;
}

.contacts-more-toggle svg {
  width: 18px;
  height: 18px;
  transition: transform 0.15s ease;
}

.contacts-more-toggle svg.expanded {
  transform: rotate(90deg);
}
</style>
