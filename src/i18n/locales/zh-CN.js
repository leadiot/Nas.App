// 简体中文文案聚合：作为默认语言随入口静态加载。
import common from "../messages/common/zh-CN.js";
import files from "../messages/files/zh-CN.js";
import sync from "../messages/sync/zh-CN.js";
import addons from "../messages/addons/zh-CN.js";
import app from "../messages/app/zh-CN.js";
import viewer from "../messages/viewer/zh-CN.js";
import share from "../messages/share/zh-CN.js";
import photo from "../messages/photo/zh-CN.js";

export default { ...common, ...files, ...sync, ...addons, ...app, ...viewer, ...share, ...photo };
