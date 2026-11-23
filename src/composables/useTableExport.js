import { ref } from "vue";
import { save } from "@tauri-apps/plugin-dialog";
import { textWrite } from "@/api";
import { t } from "@/i18n";

function csvCell(value) {
  return `"${String(value ?? "").replace(/"/g, '""')}"`;
}

function exportStamp() {
  const now = new Date();
  const pad = (value) => String(value).padStart(2, "0");

  return [
    now.getFullYear(),
    pad(now.getMonth() + 1),
    pad(now.getDate()),
    "-",
    pad(now.getHours()),
    pad(now.getMinutes()),
    pad(now.getSeconds()),
  ].join("");
}

// 导出当前行：CSV 跟随列顺序与显隐，JSON 输出原始数据
export function useTableExport({ rows, columns, prefix }) {
  const exporting = ref(false);

  function buildCsv() {
    const header = columns.value.map((column) => t(column.label));
    const body = rows.value.map((row) =>
      columns.value.map((column) =>
        column.value ? column.value(row) : row[column.key],
      ),
    );

    return [header, ...body]
      .map((cells) => cells.map(csvCell).join(","))
      .join("\r\n");
  }

  async function exportList(format) {
    if (exporting.value || rows.value.length === 0) {
      return null;
    }

    exporting.value = true;

    try {
      const name = `${prefix}-${exportStamp()}.${format}`;
      const content =
        format === "csv"
          ? `\uFEFF${buildCsv()}`
          : JSON.stringify(rows.value, null, 2);
      const path = await save({
        defaultPath: name,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!path) {
        return null;
      }

      await textWrite(path, content);
      return path;
    } finally {
      exporting.value = false;
    }
  }

  return { exporting, exportList };
}
