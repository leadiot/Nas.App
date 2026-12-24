// 版本信息：前端「关于」页的唯一来源，由 scripts/release.ps1 在发布时统一维护。
// VERSION_CODE 为 x.y.z 版本号，是发布版本号的唯一来源；RELEASE_DATE 为发行日期 yyyy-MM-dd，
// 每次发布由脚本更新为当天。禁止在组件内写死版本或日期，release.ps1 只替换这两行的取值，
// 请勿改动变量名与结构，否则发布脚本会找不到替换目标。
export const VERSION_CODE = "2.2.44";
export const RELEASE_DATE = "2026-12-24";
