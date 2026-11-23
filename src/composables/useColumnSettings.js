import { computed, ref } from "vue";
import { getSetting, setSetting } from "@/api";

// 列顺序、显隐、宽度的状态与持久化
export function useColumnSettings(storageKey, defaults) {
  function buildDefaults() {
    return defaults.map((column) => ({ ...column, visible: true }));
  }

  const columns = ref(buildDefaults());
  const visibleColumns = computed(() =>
    columns.value.filter((column) => column.visible),
  );

  function save() {
    const payload = columns.value.map(({ key, visible, width }) => ({
      key,
      visible,
      width,
    }));
    setSetting(storageKey, JSON.stringify(payload)).catch(() => {});
  }

  async function load() {
    try {
      const raw = await getSetting(storageKey);
      if (!raw) {
        return;
      }

      const saved = JSON.parse(raw);
      if (!Array.isArray(saved)) {
        return;
      }

      const merged = saved
        .map((item) => {
          const base = defaults.find((column) => column.key === item?.key);
          if (!base) {
            return null;
          }

          return {
            ...base,
            visible: item.visible !== false,
            width: Number(item.width) >= 60 ? Number(item.width) : 0,
          };
        })
        .filter(Boolean);

      defaults.forEach((base) => {
        if (!merged.some((column) => column.key === base.key)) {
          merged.push({ ...base, visible: true });
        }
      });

      if (merged.length > 0) {
        columns.value = merged;
      }
    } catch {
      // 配置损坏时保留默认列
    }
  }

  function toggle(column) {
    if (column.visible && visibleColumns.value.length <= 1) {
      return;
    }

    column.visible = !column.visible;
    save();
  }

  function move(index, offset) {
    const next = index + offset;
    if (next < 0 || next >= columns.value.length) {
      return;
    }

    const list = [...columns.value];
    [list[index], list[next]] = [list[next], list[index]];
    columns.value = list;
    save();
  }

  function setWidth(column, width) {
    const value = Number(width);
    column.width = Number.isFinite(value) && value >= 60 ? Math.round(value) : 0;
    save();
  }

  function reset() {
    columns.value = buildDefaults();
    save();
  }

  return { columns, visibleColumns, load, toggle, move, setWidth, reset };
}
