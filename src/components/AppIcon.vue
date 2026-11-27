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
  "chevron-right": { paths: ["M9 6l6 6-6 6"] },
  "chevron-left": { paths: ["M15 5l-7 7 7 7"] },
  file: { paths: ["M6 2h7l5 5v15H6z", "M13 2v5h5"] },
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
  close: { size: 16, paths: ["M4 4l8 8M12 4l-8 8"] },
  trash: { paths: ["M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13M10 11v6M14 11v6"] },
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
