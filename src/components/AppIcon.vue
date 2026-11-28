<!--
 * 通用图标：按名称渲染 16/24 两种尺寸的线性或面性图标，颜色继承 currentColor。
 -->
<script setup>
import { computed } from "vue";

const ICONS = {
  plus: { paths: ["M12 5v14M5 12h14"] },
  folder: {
    fill: true,
    paths: ["M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2z"],
  },
  play: { fill: true, paths: ["M8 5v14l11-7z"] },
  pause: { fill: true, paths: ["M7 5h4v14H7zM13 5h4v14h-4z"] },
  music: { paths: ["M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z"] },
  "skip-previous": { fill: true, paths: ["M6 6h2v12H6zM20 6v12l-9-6z"] },
  "skip-next": { fill: true, paths: ["M16 6h2v12h-2zM4 6l9 6-9 6z"] },
  repeat: {
    paths: ["M17 2l4 4-4 4", "M3 11V9a3 3 0 0 1 3-3h15", "M7 22l-4-4 4-4", "M21 13v2a3 3 0 0 1-3 3H3"],
  },
  shuffle: {
    paths: ["M16 3h5v5", "M4 20L21 3", "M21 16v5h-5", "M15 15l6 6", "M4 4l5 5"],
  },
  list: { paths: ["M3 5h18", "M3 12h18", "M3 19h18"] },
  timer: { paths: ["M12 2a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M12 7v5l4 2"] },
  fullscreen: { paths: ["M4 9V4h5", "M15 4h5v5", "M20 15v5h-5", "M9 20H4v-5"] },
  "fullscreen-exit": { paths: ["M9 4v5H4", "M20 9h-5V4", "M15 20v-5h5", "M4 15h5v5"] },
  "chevron-left": { paths: ["M15 6l-6 6 6 6"] },
  "chevron-right": { paths: ["M9 6l6 6-6 6"] },
  more: {
    fill: true,
    rects: [
      { x: 4, y: 10, width: 4, height: 4, rx: 2 },
      { x: 10, y: 10, width: 4, height: 4, rx: 2 },
      { x: 16, y: 10, width: 4, height: 4, rx: 2 },
    ],
  },
  "arrow-back": {
    fill: true,
    paths: ["M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z"],
  },
  "nav-home": {
    fill: true,
    paths: ["M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z"],
  },
  "nav-folders": {
    fill: true,
    paths: [
      "M10 4l2 2h8a2 2 0 0 1 2 2v3.5a6.5 6.5 0 0 0-6.5 6c0 .89.18 1.73.5 2.5H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h6z",
      "M19 12v1.5a4 4 0 0 1 3.33 6.21l-1.09-1.09a2.5 2.5 0 0 0-2.24-3.62v1.5l-2.25-2.25L19 12z",
      "M19 23v-1.5a4 4 0 0 1-4-4c0-.82.25-1.58.67-2.21l1.09 1.09a2.5 2.5 0 0 0 2.24 3.62v-1.5l2.25 2.25L19 23z",
    ],
  },
  "nav-remote": {
    fill: true,
    paths: [
      "M19.35 10.04A7.49 7.49 0 0 0 12 4a7.48 7.48 0 0 0-6.65 4.04A5.994 5.994 0 0 0 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96z",
    ],
  },
  "nav-mine": {
    fill: true,
    paths: [
      "M3 5v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2zm12 4a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM6 17c0-2 4-3.1 6-3.1s6 1.1 6 3.1v1H6v-1z",
    ],
  },
  avatar: {
    fill: true,
    paths: [
      "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 3a3 3 0 1 1 0 6 3 3 0 0 1 0-6zm0 14.2c-2.5 0-4.71-1.28-6-3.22.03-1.99 4-3.08 6-3.08 1.99 0 5.97 1.09 6 3.08-1.29 1.94-3.5 3.22-6 3.22z",
    ],
  },
  file: { paths: ["M6 2h7l5 5v15H6z", "M13 2v5h5"] },
  "doc-text": {
    paths: ["M6 2h7l5 5v15H6z", "M13 2v5h5", "M9 12h6", "M9 16h6"],
  },
  image: {
    paths: ["M3 5h18v14H3z", "M3 16l5-5 4 4 3-3 6 6"],
    rects: [{ x: 15, y: 8, width: 2, height: 2, rx: 1 }],
  },
  office: {
    paths: ["M5 3h14v18H5z", "M9 7h6", "M9 11h6", "M9 15h3"],
  },
  archive: {
    paths: ["M3 4h18v4H3z", "M5 8v13h14V8", "M10 12h4"],
  },
  refresh: { paths: ["M20 12a8 8 0 1 1-2.34-5.66", "M20 4v6h-6"] },
  search: {
    paths: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M20.5 20.5 16 16"],
  },
  "arrow-up": { paths: ["M12 19V5", "M6 11l6-6 6 6"] },
  "arrow-down": { paths: ["M12 5v14", "M6 13l6 6 6-6"] },
  circle: { paths: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z"] },
  phone: {
    paths: ["M6.6 3h3l1.5 4.5-2 1.4a15 15 0 0 0 6 6l1.4-2L21 14.4v3a2 2 0 0 1-2.2 2A17 17 0 0 1 4.6 5.2 2 2 0 0 1 6.6 3z"],
  },
  chat: { paths: ["M4 4h16v12H8l-4 4z"] },
  calendar: {
    paths: ["M4 6h16v15H4z", "M8 3v6", "M16 3v6", "M4 11h16"],
  },
  label: { paths: ["M3 5h12l6 7-6 7H3z"] },
  users: {
    paths: [
      "M9 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
      "M2 21v-2a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v2z",
      "M17 4a4 4 0 0 1 0 8",
      "M18 14a5 5 0 0 1 4 5v2h-3",
    ],
  },
  game: {
    paths: [
      "M7 8h10a5 5 0 0 1 5 5v2a3 3 0 0 1-5 2l-1-1H8l-1 1a3 3 0 0 1-5-2v-2a5 5 0 0 1 5-5z",
      "M8 12v4",
      "M6 14h4",
      "M16 13h.01",
      "M18 15h.01",
    ],
  },
  trophy: {
    paths: ["M7 4h10v5a5 5 0 0 1-10 0z", "M7 6H4v2a3 3 0 0 0 3 3", "M17 6h3v2a3 3 0 0 1-3 3", "M12 14v4", "M8 20h8"],
  },
  device: { paths: ["M3 5h18v11H3z", "M9 20h6", "M12 16v4"] },
  globe: {
    paths: [
      "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z",
      "M3 12h18",
      "M12 3c2.5 2.6 3.8 5.6 3.8 9S14.5 18.4 12 21c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z",
    ],
  },
  lock: {
    paths: ["M8 10V7a4 4 0 0 1 8 0v3"],
    rects: [{ x: 4, y: 10, width: 16, height: 10, rx: 2 }],
  },
  check: { size: 16, paths: ["M3 8.5 6.5 12 13 4.5"] },
  download: { size: 16, paths: ["M8 2v8", "M4.5 6.5 8 10l3.5-3.5", "M3 13h10"] },
  rotate: {
    paths: [
      "M17.65 6.35C16.2 4.9 14.21 4 12 4c-4.42 0-7.99 3.58-7.99 8s3.57 8 7.99 8c3.73 0 6.84-2.55 7.73-6h-2.08c-.82 2.33-3.04 4-5.65 4-3.31 0-6-2.69-6-6s2.69-6 6-6c1.66 0 3.14.69 4.22 1.78L13 11h7V4z",
    ],
  },
  share: {
    paths: [
      "M18 16.08c-.76 0-1.44.3-1.96.77L8.91 12.7c.05-.23.09-.46.09-.7s-.04-.47-.09-.7l7.05-4.11c.54.5 1.25.81 2.04.81 1.66 0 3-1.34 3-3s-1.34-3-3-3-3 1.34-3 3c0 .24.04.47.09.7L8.04 9.81C7.5 9.31 6.79 9 6 9c-1.66 0-3 1.34-3 3s1.34 3 3 3c.79 0 1.5-.31 2.04-.81l7.12 4.16c-.05.21-.08.43-.08.65 0 1.61 1.31 2.92 2.92 2.92s2.92-1.31 2.92-2.92-1.31-2.92-2.92-2.92z",
    ],
  },
  close: { size: 16, paths: ["M4 4l8 8M12 4l-8 8"] },
  trash: { paths: ["M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13M10 11v6M14 11v6"] },
  edit: { paths: ["M4 20h4l10-10-4-4L4 16v4z", "M14 6l4 4"] },
  mail: { paths: ["M3 6h18v12H3z", "M3 7l9 6 9-6"] },
  columns: {
    size: 16,
    rects: [{ x: 2, y: 3, width: 12, height: 10, rx: 1.5 }],
    paths: ["M6.5 3v10", "M10 3v10"],
  },
};

const props = defineProps({
  name: { type: String, required: true },
});

const icon = computed(() => ICONS[props.name] ?? { paths: [] });
const size = computed(() => icon.value.size ?? 24);
const viewBox = computed(() => `0 0 ${size.value} ${size.value}`);
const shape = computed(() =>
  icon.value.fill
    ? { fill: "currentColor" }
    : {
      fill: "none",
      stroke: "currentColor",
      "stroke-width": size.value === 16 ? 1.5 : 2,
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
    },
);
</script>

<template>
  <svg :viewBox="viewBox" v-bind="shape" aria-hidden="true">
    <rect v-for="(rect, index) in icon.rects ?? []" :key="`rect-${index}`" v-bind="rect" />
    <path v-for="d in icon.paths" :key="d" :d="d" />
  </svg>
</template>
