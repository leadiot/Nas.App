import { reactive } from "vue";

/** 移动端「应用」包内二级页参数：音乐歌单详情 / 相册图片网格。 */
export const appDetail = reactive({
  kind: "",
  headerId: "",
  name: "",
  group: "",
  date: "",
  token: 0,
});

export function openAppDetail(kind, { headerId = "", name = "", group = "", date = "" } = {}) {
  appDetail.kind = kind;
  appDetail.headerId = String(headerId);
  appDetail.name = name || "";
  appDetail.group = group || "";
  appDetail.date = date || "";
  appDetail.token += 1;
}
