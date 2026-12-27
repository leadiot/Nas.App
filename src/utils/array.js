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
