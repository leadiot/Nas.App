import { serverPreviewKind } from "./fileTypeRules";

/** 按服务端后缀规则判定预览分流类型；规则未就绪或未知时返回空串。 */
export function mediaKind(name) {
  return serverPreviewKind(name);
}
