import { computed, ref } from "vue";
import { getSetting, setSetting } from "@/api";

// 列顺序、显隐、宽度的状态与持久化
export function useColumnSettings(storageKey, defaults, options = {}) {
  const { legacyKey = "" } = options;

  function buildDefaults() {
    return defaults.map((column) => ({ ...column, visible: true }));
  }

  const columns = ref(buildDefaults());
  const visibleColumns = computed(() =>
    columns.value.filter((column) => column.visible),
  );

  // 浏览器预览没有 Tauri 运行时，配置退回 localStorage，刷新后仍可保留
  const previewMode =
    typeof window === "undefined" || !("__TAURI_INTERNALS__" in window);

  function readValue(key) {
    if (previewMode) {
      try {
        return Promise.resolve(window.localStorage.getItem(key) ?? "");
      } catch {
        return Promise.resolve("");
      }
    }

    return getSetting(key);
  }

  function writeValue(key, value) {
    if (previewMode) {
      try {
        window.localStorage.setItem(key, value);
      } catch {
        // 忽略存储不可用的情况
      }

      return Promise.resolve();
    }

    return setSetting(key, value);
  }

  // 写入串行执行：连续调整列时，避免较早的请求后返回并覆盖新配置
  let pending = Promise.resolve();

  function save() {
    const payload = columns.value.map(({ key, visible, width }) => ({
      key,
      visible,
      width,
    }));
    const value = JSON.stringify(payload);

    pending = pending
      .catch(() => {})
      .then(() => writeValue(storageKey, value))
      .catch((error) => {
        console.warn(`[columns] 保存 ${storageKey} 失败`, error);
      });
  }

  function apply(raw) {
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
  }

  async function load() {
    try {
      const raw = await readValue(storageKey);
      if (raw) {
        apply(raw);
        return;
      }
    } catch (error) {
      console.warn(`[columns] 读取 ${storageKey} 失败`, error);
      return;
    }

    if (!legacyKey) {
      return;
    }

    // 旧键迁移：读取一次旧配置并写入新键，避免重命名后配置回退为默认
    try {
      const legacy = await readValue(legacyKey);
      if (!legacy) {
        return;
      }

      apply(legacy);
      save();
    } catch (error) {
      console.warn(`[columns] 迁移 ${legacyKey} 失败`, error);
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
