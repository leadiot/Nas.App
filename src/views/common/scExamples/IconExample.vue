<script setup>
import ScExampleBlock from "@/components/ScExampleBlock.vue";
import ScIcon from "@/components/ScIcon.vue";

const ICON_SAMPLES = [
  "folder", "draft", "search", "refresh", "add", "close", "check", "download",
  "edit", "delete", "send", "lock", "image", "music_note", "play_arrow", "call",
  "calendar_month", "group", "globe", "notes", "gamepad", "scan", "github", "gitee",
  "check_box", "check_box_outline", "check_box_outline_blank",
  "check_circle", "check_circle_outline_outline", "circle", "circle_outline",
  "radio_button_checked", "radio_button_unchecked", "restore", "delete_forever",
  "arrow_back", "arrow_upward", "cloud_upload", "create_new_folder",
  "folderarrowdown", "foldersync", "lockopen",
];

const code = `<script setup>
import ScIcon from "@/components/ScIcon.vue";
<\/script>

<template>
  <!-- name 为图标名；不传 size / color 时继承外部 CSS -->
  <ScIcon name="folder" />
  <ScIcon name="search" />
  <ScIcon name="refresh" />

  <!-- size：数字按 px，字符串按 CSS 尺寸；color 覆盖 currentColor -->
  <ScIcon name="add" :size="24" color="var(--sc-primary)" />
  <ScIcon name="check" size="2rem" color="var(--sc-success)" />
</template>`;

const propsInfo = [
  { name: "name", type: "string", default: "必填", desc: "Material Symbols 名称（snake_case）；品牌图标见 CUSTOM_ICONS" },
  { name: "filled", type: "boolean", default: "true", desc: "FILL 轴：false 取空心路径（目前用于 favorite）" },
  { name: "size", type: "number | string", default: "null", desc: "显示尺寸；数字按 px，字符串按 CSS 尺寸。不传沿用外部 CSS" },
  { name: "color", type: "string", default: '""', desc: "图标颜色；不传继承 currentColor" },
  { name: "class / style", type: "—", default: "—", desc: "仍可用于局部覆盖，属性不传时行为不变" },
];
</script>

<template>
  <ScExampleBlock
    title="ScIcon"
    description="sc 体系图标，全项目统一引用。Material Symbols 命名（rounded / FILL 1），SVG 内联、颜色继承 currentColor。"
    :code="code"
    :props-info="propsInfo"
  >
    <div class="icon-props-demo">
      <span><ScIcon name="add" :size="20" color="var(--sc-primary)" /> size=20 / primary</span>
      <span><ScIcon name="check" size="2rem" color="var(--sc-success)" /> size=2rem / success</span>
      <span><ScIcon name="close" :size="28" color="var(--sc-error)" /> size=28 / error</span>
    </div>

    <div class="icon-grid">
      <div v-for="name in ICON_SAMPLES" :key="name" class="icon-cell">
        <ScIcon :name="name" :size="22" color="var(--sc-primary)" />
        <span>{{ name }}</span>
      </div>
    </div>
  </ScExampleBlock>
</template>

<style scoped>
.icon-props-demo {
  display: flex;
  flex-wrap: wrap;
  gap: 12px 20px;
  align-items: center;
  width: 100%;
  margin-bottom: 12px;
  color: var(--sc-on-surface-variant);
  font-size: 12px;
}

.icon-props-demo span {
  display: inline-flex;
  gap: 6px;
  align-items: center;
}

.icon-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
  gap: 10px;
  width: 100%;
}
.icon-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 10px 4px;
  border: 1px solid var(--sc-outline);
  border-radius: var(--sc-radius-sm);
  font-size: 11px;
  color: var(--sc-on-surface-variant);
}
</style>
