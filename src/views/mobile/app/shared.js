/** views/mobile/app 共享的数据归一化工具。 */

/** 服务端信封 data 可能是数组、{items}、{records} 或 null，统一成数组。 */
export function asArray(value) {
  if (Array.isArray(value)) {
    return value;
  }
  if (value && typeof value === "object") {
    for (const key of ["items", "records", "list", "rows", "data"]) {
      if (Array.isArray(value[key])) {
        return value[key];
      }
    }
  }
  return [];
}

/** 分页结果：兼容 {items,totalPages} 与直接数组。 */
export function pageOf(value) {
  if (Array.isArray(value)) {
    return { items: value, totalPages: 1 };
  }
  return {
    items: asArray(value),
    totalPages: Number(value?.totalPages ?? value?.total_pages ?? 1) || 1,
  };
}

/** 把对象转成字符串查询参数，跳过空值。 */
export function queryOf(input) {
  const query = {};
  for (const [key, value] of Object.entries(input ?? {})) {
    if (value !== undefined && value !== null && value !== "") {
      query[key] = String(value);
    }
  }
  return query;
}

/** 读取用户选择的 JSON 文件（便签/短信/通话记录导入）。 */
export function readJsonFile(file) {
  return new Promise((resolve, reject) => {
    if (!file) {
      reject(new Error("no file"));
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const data = JSON.parse(String(reader.result));
        if (Array.isArray(data)) {
          resolve(data);
          return;
        }
        if (data && typeof data === "object") {
          const keys = ["items", "records", "list", "rows", "data"];
          if (keys.some((key) => Array.isArray(data[key]))) {
            resolve(asArray(data));
          } else {
            // 原生便签导入同时支持数组和单个 JSON 对象。
            resolve([data]);
          }
          return;
        }
        resolve([]);
      } catch (error) {
        reject(error);
      }
    };
    reader.onerror = () => reject(reader.error ?? new Error("read failed"));
    reader.readAsText(file);
  });
}

/** 浏览器端下载文本文件（原生页面的导出降级）。 */
export function downloadText(name, content, type = "text/plain;charset=utf-8") {
  const blob = new Blob([content], { type });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** 服务端图片字段可能是 base64、data URL 或 http(s) 地址。 */
export function resolveImage(value) {
  const text = String(value ?? "").trim();
  if (!text) {
    return "";
  }
  if (/^(https?:|data:|blob:)/i.test(text)) {
    return text;
  }
  return `data:image/jpeg;base64,${text.replace(/\s/g, "")}`;
}
