import { reactive } from "vue";

/** 「应用」包内二级页参数：音乐歌单详情。 */
export const appDetail = reactive({
  kind: "",
  headerId: "",
  name: "",
  token: 0,
});

export function openAppDetail(kind, { headerId = "", name = "" } = {}) {
  appDetail.kind = kind;
  appDetail.headerId = String(headerId);
  appDetail.name = name || "";
  appDetail.token += 1;
}
