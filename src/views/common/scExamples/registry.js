/**
 * sc 组件示例注册表：单一来源，聚合页据此渲染左侧列表与右侧示例。
 * 每个示例是独立 SFC（说明 + 实时演示 + 可复制使用代码 + Props 表）。
 */
import { defineAsyncComponent } from "vue";

const example = (loader) => defineAsyncComponent(loader);

export const scExamples = [
  {
    key: "page",
    name: "ScPage",
    group: "shell",
    component: example(() => import("./PageExample.vue")),
  },
  {
    key: "appBar",
    name: "ScAppBar / ScNoticeBar",
    group: "shell",
    component: example(() => import("./AppBarExample.vue")),
  },
  {
    key: "panel",
    name: "ScPanel",
    group: "shell",
    component: example(() => import("./PanelExample.vue")),
  },
  {
    key: "button",
    name: "ScButton",
    group: "base",
    component: example(() => import("./ButtonExample.vue")),
  },
  {
    key: "fab",
    name: "ScFab",
    group: "base",
    component: example(() => import("./FabExample.vue")),
  },
  {
    key: "progress",
    name: "ScProgress",
    group: "base",
    component: example(() => import("./ProgressExample.vue")),
  },
  {
    key: "slider",
    name: "ScSlider",
    group: "base",
    component: example(() => import("./SliderExample.vue")),
  },
  {
    key: "colorPicker",
    name: "ScColorPicker",
    group: "base",
    component: example(() => import("./ColorPickerExample.vue")),
  },
  {
    key: "input",
    name: "ScInput",
    group: "base",
    component: example(() => import("./InputExample.vue")),
  },
  {
    key: "inputGroup",
    name: "ScInputGroup",
    group: "base",
    component: example(() => import("./InputGroupExample.vue")),
  },
  {
    key: "select",
    name: "ScSelect",
    group: "base",
    component: example(() => import("./SelectExample.vue")),
  },
  {
    key: "dialog",
    name: "ScDialog",
    group: "base",
    component: example(() => import("./DialogExample.vue")),
  },
  {
    key: "drawer",
    name: "ScDrawer",
    group: "base",
    component: example(() => import("./DrawerExample.vue")),
  },
  {
    key: "choiceDialog",
    name: "ScChoiceDialog",
    group: "base",
    component: example(() => import("./ChoiceDialogExample.vue")),
  },
  {
    key: "upload",
    name: "ScUpload",
    group: "base",
    component: example(() => import("./UploadExample.vue")),
  },
  {
    key: "card",
    name: "ScCard",
    group: "base",
    component: example(() => import("./CardExample.vue")),
  },
  {
    key: "list",
    name: "ScList",
    group: "base",
    component: example(() => import("./ListExample.vue")),
  },
  {
    key: "checkbox",
    name: "ScCheckbox",
    group: "base",
    component: example(() => import("./CheckboxExample.vue")),
  },
  {
    key: "radio",
    name: "ScRadio",
    group: "base",
    component: example(() => import("./RadioExample.vue")),
  },
  {
    key: "thumbnail",
    name: "ScThumbnail",
    group: "base",
    component: example(() => import("./ThumbnailExample.vue")),
  },
  {
    key: "avatar",
    name: "ScAvatar",
    group: "base",
    component: example(() => import("./AvatarExample.vue")),
  },
  {
    key: "switch",
    name: "ScSwitch",
    group: "base",
    component: example(() => import("./SwitchExample.vue")),
  },
  {
    key: "tabs",
    name: "ScTabs",
    group: "base",
    component: example(() => import("./TabsExample.vue")),
  },
  {
    key: "segmented",
    name: "ScSegmented",
    group: "base",
    component: example(() => import("./SegmentedExample.vue")),
  },
  {
    key: "popupMenu",
    name: "ScPopupMenu",
    group: "base",
    component: example(() => import("./PopupMenuExample.vue")),
  },
  {
    key: "tag",
    name: "ScTag",
    group: "base",
    component: example(() => import("./TagExample.vue")),
  },
  {
    key: "icon",
    name: "ScIcon",
    group: "base",
    component: example(() => import("./IconExample.vue")),
  },
  {
    key: "breadcrumb",
    name: "ScBreadcrumb",
    group: "shell",
    component: example(() => import("./BreadcrumbExample.vue")),
  },
  {
    key: "toast",
    name: "ScToast",
    group: "base",
    component: example(() => import("./ToastExample.vue")),
  },
  {
    key: "table",
    name: "ScTable",
    group: "platform",
    component: example(() => import("./TableExample.vue")),
  },
  {
    key: "swiperow",
    name: "ScSwipeRow",
    group: "platform",
    component: example(() => import("./SwipeRowExample.vue")),
  },
  {
    key: "loadmore",
    name: "ScLoadMore",
    group: "platform",
    component: example(() => import("./LoadMoreExample.vue")),
  },
  {
    key: "fullscreenDialog",
    name: "ScFullscreenDialog",
    group: "platform",
    component: example(() => import("./FullscreenDialogExample.vue")),
  },
  {
    key: "scanner",
    name: "ScScanner",
    group: "platform",
    component: example(() => import("./ScannerExample.vue")),
  },
  {
    key: "tree",
    name: "ScTree",
    group: "platform",
    component: example(() => import("./TreeExample.vue")),
  },
];

export const exampleGroups = [
  { key: "shell", titleKey: "scdemo.group.shell" },
  { key: "base", titleKey: "scdemo.group.base" },
  { key: "platform", titleKey: "scdemo.group.platform" },
];
