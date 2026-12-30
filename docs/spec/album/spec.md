# 相册功能规格

> 状态：批次 1~3 客户端已落地（T1/T2/T3/T4/T6/T8/T9/T10），待真机联调与服务协同；T7 暂缓
> 日期：2026-12-27
> 范围：Nas.App（Tauri 2 + Rust + Vue 3）双端同步上线；对接 Nas.Net 服务端现有相册接口；文件级 TAG 与备注属跨文件通用能力，见 `docs/spec/file-metadata/spec.md`

## 1. 已确认决策

| 项 | 结论 |
| --- | --- |
| 技术路线 | 路线 B：启用服务端相册分组与自建相册接口，客户端补齐强类型 Rust 命令与双端页面 |
| 平台范围 | 桌面端与移动端同步上线，**只走首页快捷入口与「全部应用」列表，不占桌面侧边菜单** |
| 内容范围 | 仅远端照片（`kind = 41`），**不含视频**，**不含私密空间**（客户端按空间段排除） |
| 分组维度 | 月份、**地点（`nas_doc_image.location` 景点 / 区域）**、**标签（文件级 TAG 的图片视图）**、分类（自建相册）、人像，五项 + 「全部」 |
| 管理动作 | 查看、加入/移出相册、**手动打/删 TAG、写备注（文件级通用能力）**、批量选删、设为壁纸、分享；删除原文件（软删进回收站） |
| 解析能力 | 展示后台 EXIF / GPS / 主色 / 人脸解析结果，支持智能筛选、照片详情、人像分组与重命名；地点聚合已落地（`nas_doc_image_location` 表统计景点 / 区域照片数，支持改名与自定义封面），人脸框叠加按服务端接口就绪情况分阶段 |
| 缩略图（已落地） | 服务端 `GET /Api/NasFile/Vt/{id}` 输出 360px WebP（质量 80，保留透明），存量 `.jpg/.png` 首次访问按原图重编码；客户端网格走 `Vt`，404 逐项回退 `Df` 原图，查看器始终 `Df` |
| 人脸裁剪图（已落地） | 后台分析输出 160×160 WebP（质量 80，保留 Alpha）到 `nas/faces/{userCodes}/{image_id}_{n}.webp`；`GET /Api/NasFile/Face/{faceId}` 优先 WebP，命中存量 JPG 或缓存缺失时按人脸框从原图重编码并原子落盘、清理旧文件 |
| 服务端协同项 | 缩略图端点、人脸列表接口、人脸封面赋值、月份 `type` 过滤；与客户端解耦，不阻塞 T1~T6 |
| 远期 AI 能力 | 仅规划与架构预留，**短期不实现**（见 §7） |
| 文件类型判定（前置） | 复用 `scm_res_ext` 让用户维护「后缀 → kind」映射，替换两端硬编码；`kind=41` 协议口径不变（见 `docs/spec/file-metadata/spec.md` §7） |

## 2. 服务端契约核对（实测 + 源码）

服务端源码位于 `D:\workspace\Git\Nas.Net`，演示服务 `http://demo.c-nas.net`（设备码 `T10000000010`）。已用只读请求实测 `/Api` 接口，并对照源码 `Nas.Server/{App/PhotoHeader,App/PhotoDetail,Doc/ImageDate,Doc/ImageTag,Doc/ImageFaceGroup}`。

### 2.1 统一协议

- 统一信封 `{ code, message, data }`，成功码 `200`；鉴权头 `Authorization: Terminal base64(...)`，由 `api.rs::build_authorization` 构造。
- 网络传输层（请求体 / 查询参数 / 响应字段）统一为**小写下划线**（`res_id`、`shoot_time`、`namec`、`total_items`、`header_id`），见 `docs/spec/api-snake-case-contract.md`；Long 与毫秒时间戳常以字符串下发。Rust DTO 沿用 `#[serde(default, alias = "...")]` + `de::i64_or_string` / `de::text` 兼容；存量查询参数按 IMP-03-b 补别名后收敛。
- 分组列表分页返回 `{ items, totalItems, totalPages, id }`，`totalPages` 为字符串；每项 `qty` 为数量。

### 2.2 分组与图片接口

| 分组 | 分组列表 `GET /Api/.../Pages` | 分组图片 `GET /Api/.../Images` | 分组字段 |
| --- | --- | --- | --- |
| 月份 | `/NasDocImageDate/Pages` | `/NasDocImageDate/Images` | `id`, `date`（如 `2026-12`）, `qty` |
| 标签（**调整为文件级**） | `GET /NasResTag/List`（标签字典） | `GET /NasResFileTag/Files?kind=41`（文件级关联） | `id`, `namec`, `qty`；详见 `docs/spec/file-metadata/spec.md` |
| 自建相册 | `/NasAppPhotoHeader/Pages` | `/NasAppPhotoHeader/Images` | `id`, `namec`, `qty`, `cover` |
| 人像 | `/NasDocImageFaceGroup/Pages` | `/NasDocImageFaceGroup/Images` | `id`, `namec`, `qty`, `face_id`（默认展示人脸） |
| 全部 | `GET /NasResFile/Pages?opt=2&kind=41&dir_id=0` | 同左 | `FileEntry` 现有结构 |

`/Images` 的 `NasDocImageDvo` 条目字段：`id`（`nas_doc_image` 分析记录主键，**不是文件 resId**）、`res_id`（`nas_res_file.id`，用于 Vf 预览、软删、分享、壁纸）、`dir_id`、`path`（服务端物理路径）、`name`、`size`、`width`、`height`、`shoot_time`、`shoot_date`、`exif_json`、`handle`、`result`、`update_time` 等。

**实测差异（重要）**：演示服务端与本地 `Nas.Net` 源码的 `/Images` 过滤参数不一致：

- 本地源码 `NasDocImageDateService.GetImagesAsync` 用 `a.shoot_date == request.id`（`shoot_date` 存日期分组记录 id），客户端应传 `id=<分组id>`；`NasAppPhotoHeaderService` 用 `request.id` 匹配 `header_id`；`NasDocImageFaceGroupService` 同样用 `request.id`。标签分组不走 `/Images`，改用 `GET /NasResFileTag/Files?tag_id=&kind=41`。
- 演示服务实测：`/NasDocImageDate/Images?id=<分组id>` 返回 `0` 条；`?date=2026-12`（或 `name` / `key` 传同名月份）返回 19 条，与 `qty` 一致；`?id=2026-12` 报「参数不能为空」；`/NasDocImageDate/Pages?key=2026` 也支持关键字过滤（本地源码 `GetPagesAsync` 无 key 过滤）。

**兼容策略**：`/Images` 请求先传 `id=<分组id>`；若返回空且分组 `qty > 0`，再以分组展示名回退请求 `date=<date>`（月份）或 `name=<namec>`（其余分组）。同一回退逻辑封装在 Rust `api/photo.rs`，前端无感知。写接口在目标服务端做一次真机联调后再固定首选策略。

**标签口径统一**：上表中的「标签」分组与照片详情的「自动标签」均已统一为文件级 TAG（字典 `nas_res_tag` + 关联 `nas_res_file_tag`，`source=2` 表示自动），与远端文件浏览共用同一套标签；原 `nas_doc_image_tag` 已在 DB Ver:23 迁入 `nas_res_file_tag(source=2)` 并删除，自动标签改由 `GET /NasResFileTag/List?res_id=` 过滤 `source=2` 只读展示，不作为手动打标目标。完整契约见 `docs/spec/file-metadata/spec.md`。

### 2.3 自建相册与关联的写接口

| 动作 | 路由 | 入参 | 说明 |
| --- | --- | --- | --- |
| 新建相册 | `POST /Api/NasAppPhotoHeader` | `{ namec }` | 服务端重名报「已存在相同名称的音乐列表！」（复制音乐模块文案），前端需本地校验并重报清晰文案 |
| 相册更名 | `PUT /Api/NasAppPhotoHeader` | `{ id, namec }` | 仅更新 `namec` |
| 删除相册 | `DELETE /Api/NasAppPhotoHeader?ids=...` | 逗号分隔 id | 只删相册记录，不动原文件 |
| 加入相册 | `POST /Api/NasAppPhotoDetail` | `{ header_id, res_id, namec }` | `namec` 为 `[Required]`，按 `res_id + header_id` 去重 |
| 移出相册 | `DELETE /Api/NasAppPhotoDetail?ids=...` | `detail.id` 逗号分隔 | 只删关联记录，**不删原文件** |

服务端已知缺陷（客户端规避，不改服务端）：`NasAppPhotoDetailService.DeleteAsync` 在删除后调用 `UpdateHeaderQtyAsync(id)` 时误传 `detail.id` 而非 `header_id`，导致相册 `qty` 计数不准；因此相册列表的 `qty` 仅作参考，进入相册后以实际 `/Images` 返回的 `totalItems` 为准。

### 2.4 删除原文件、媒体直链与缩略图服务

- 删除原文件统一走 `remoteDelete([resId])` → `DELETE /Api/NasResFile?ids=...`（软删进回收站，不传 space）。
- 图片预览走 `remoteMediaUrl(resId)` → `/Api/NasFile/Df/{id}`（服务端 `DownloadFileAsync`，直接 `PhysicalFile` 流式输出 `application/octet-stream` + `Content-Disposition: attachment`，支持 Range/206；无需 Authorization）。**2026-12-30 调整**：此前走 `Vf`（`inline` + 图片 MIME），超大图片在部分 WebView / 服务端下查看失败，统一改为 `Df` 以复用下载端的流式管线；`Vf` 仍保留给服务端 `Vt` 回退与文本小文件预览使用。演示服务对 `Vf` 的实测（不处理任何尺寸参数）：

  | 图片 resId | Vf 实际返回 | 体积 | `?w=200` / `?width=200` / `?thumb=1` / `?size=200` / `?thumb=true` / `?t=1` / `?s=200` |
  | --- | --- | --- | --- |
  | `2136961539666743296` | JPEG 2000×3556 | 201,682 B | 全部返回同一原图（Content-Length 不变） |
  | `2136961752129212416` | JPEG 1080×1920 | 1,267,500 B | 同上 |

- **后台缩略图生成（已落地）**（源码 `Nas.Server/Config/ThumbnailConfig.cs`、`Nas.Image/ImageAnalyzer.cs`、`Nas.Server/Doc/ImageAnalysis/ImageAnalysisService.cs`、`Nas.Net/Controllers/NasFileController.cs`）：
  - 后台图片分析流水线在解析 EXIF / 颜色 / 人脸之前生成缩略图，输出路径 `{ThumbPath}/{userCodes}/{bucket}/{res_id}.webp`（`bucket` 为 `res_id` 低 8 位的两位十六进制，共 256 桶；默认 `nas/thumbs/X0001030/0a/{res_id}.webp`）；生成成功后精确清理同 `res_id` 的旧路径缓存（用户分桶根与全局根的 `.webp` / `.jpg` / `.png`）。
  - **派生缓存目录口径（2026-12-27 确认，2026-12-28 缩略图补二级分桶）**：缩略图 `nas/thumbs/{userCodes}/{bucket}/`、人脸裁剪图 `nas/faces/{userCodes}/`、同步目录过滤规则 `nas/rules/{userCodes}/` 统一为「全局缓存根 + 用户分桶」，**不放入 `nas/{userCodes}/` 用户文件目录**，避免同名目录冲突与缓存被当作用户文件同步/备份；`user_codes` 经白名单校验防路径穿越。缩略图在用户分桶下再按 `res_id` **低位**派生 256 个二级桶（`EnvConfigExt.GetUserThumbDir`），避免单用户十万级图片集中在一个目录导致目录元数据操作与遍历退化，同时防止批量导入时写入挤在少数桶。存量扁平文件按访问渐进迁移（缩略图重编码到新桶并精确删旧、规则首次读取迁移、人脸重新分析或重置时清理），不做全量搬迁或目录枚举。
  - 尺寸与编码：`ThumbSize = 360`（最大边不超过 360px 按比例缩放，不放大），`ThumbQuality = 80` 的 **WebP（方案 A）**（`ImageAnalyzer.GenerateThumbnailInternal` 按输出扩展名选择 WebP/JPEG/PNG 编码器；`.webp` 与 `.png` 保留 Alpha 通道，仅 `.jpg/.jpeg` 转 RGB24）；配置节 `Thumbnail` 可调 `ThumbSize` / `ThumbQuality` / `FitWidth` / `ThumbPath`。
  - 选用 WebP 的依据：Tauri 2 的 WebView2（最低 86.0.616.0）、Android System WebView（`minSdkVersion = 24`）、WebKitGTK（2.0+）均完整支持静态与透明 WebP；caniuse 全球支持率约 97.3%。客户端无需 `<picture>` 或能力探测。
  - 缩略图生成失败只记日志，不影响后续分析与原文件。
- **HTTP 端点（已落地）**：`NasFileController` 新增 `[NoJsonResult] [HttpGet("vt/{id}")]`（`GET /Api/NasFile/Vt/{id}`）：
  - 仅对 `kind = Image(41)` 且 `row_status = Enabled` 的文件提供缩略图，其余回退 `Vf`；
  - 读取优先级 `{userCodes}/{bucket}/{id}.webp` → 用 `ImageAnalyzer.CreateThumbnail` 从原图实时生成并原子落盘到新桶 `.webp`（成功后精确清理用户分桶根与全局根的旧路径缓存）→ 生成失败回退旧路径（用户分桶根与全局根的 `{id}.webp` / `{id}.jpg` / `{id}.png`）→ 最后回退 `ViewFileAsync(id)` 原图；
  - **存量迁移不改名**：JPEG 字节流改名 `.webp` 会以 `image/webp` 返回导致解码失败，且旧 `.jpg` 中含透明 PNG 转 JPEG 产生的黑底图；改为首次访问时按原图重新编码 WebP 覆盖生成，客户端无需清理动作。
  - `Content-Type` 按实际文件设为 `image/webp` / `image/jpeg` / `image/png`，带 `Cache-Control: public, max-age=86400`，支持 Range。
  - **删除与孤儿回收（2026-12-28 落地）**：仅永久删除（回收站清空 `NasResTrashService`、同步端 `dss = Delete` 的 `NasFolderService`）按 `res_id` 精确清理缩略图（新桶 + 旧候选路径）与关联人脸裁剪图（`nas_doc_image` → `nas_doc_image_face.face_image`），不做目录枚举；软删进回收站时保留缓存以便恢复。另有 `NasDerivedCacheCleanupService`（启动后 5 分钟、每 24 小时一次）按分桶扫描 `nas/thumbs`、`nas/faces` 并与 `nas_res_file` / `nas_doc_image` 台账比对，删除孤儿缓存兜底历史遗留与物理删除失败场景。
  - 实测 1600×1200 RGBA PNG → 360×270 WebP（质量 80）透明像素 `Alpha=0` 保留、不透明像素 `Alpha=255`，小图不放大；透明通道支持率与静态 WebP 一致（caniuse `webp-alpha` 同为约 97.3%）。
- **客户端策略（已落地）**：`src/utils/remoteUrl.js` 同步构造 `Vt` / `Df` 直链（与 Rust `api::api_url` 同口径，按 `host + resId` 缓存）；双端 `PhotoGrid` 网格走 `Vt`，`@error` 时逐项切到 `Df` 原图重试，再失败才显示破损占位；查看器始终使用 `Df` 原图。远端文件 / 文档库 / 移动端空间的图片查看通过 `remoteMediaUrl`（Rust `api::download_url`）同样走 `Df`，与音视频下载端一致。
- 分享复用 `remoteShareCreate(resId)`；设为壁纸复用 `setWallpaper(resId, name)`（按 resId 下载到临时目录后设置，属既有例外）。

### 2.5 排除私密空间与视频

- 相册接口本身不按空间过滤（`NasDocImageDvo.path` 是服务端物理路径，形如 `D:\C-SCM\Nas\Net\data\nas\X0001030\Devices\...`）。客户端在解析 `/Images` 与 `docList(kind=41)` 条目时，按路径中的空间段排除 `Secret`（私密空间），命中后从列表中剔除再送入网格与查看器；若后续服务端提供空间过滤参数，改为服务端过滤。
- `NasDocImage` 分析表与 `docList(kind=41)` 均只含图片，天然不含视频；分组页不提供视频入口。

### 2.6 后台照片解析字段契约

解析链路：`ImageAnalysisBackgroundService`（异步队列）→ `ImageAnalyzer.AnalyzeImageAsync`（缩略图 → 主色彩 → EXIF → 人脸识别）→ `ImageAnalysisService.AnalyzeAndStoreAsync`，结果写入 `nas_doc_image` 及关联表（`Nas.Image/`、`Nas.Server/Doc/ImageAnalysis/`、`Nas.Dao/Doc/Image/`）。

| 解析维度 | 产出字段 | 现成接口 / 下发方式 | 客户端用途 |
| --- | --- | --- | --- |
| 拍摄时间 | `shoot_time`、`shoot_date`（拍摄月）、`create_date`（上传月），预聚合在 `nas_doc_image_date`（`type` 1/2/3） | `/NasDocImageDate/Pages`、`/NasDocImage/GetMonthStat`、`/NasDocImage/GetListCat`；`/Images` 条目随附 `shoot_time` | 月份分组、详情展示；注意 `/NasDocImageDate/Pages` 源码未过滤 `type`，拍摄月与上传月会混排 |
| 拍摄地址 | EXIF GPS → `GeocoderService` 逆地址 → `country` / `province` / `city` / `address` / `location`、`lng` / `lat`；其中 `location` 是描述性位置（景点 / 区域 / POI，`city` 仅为行政城市） | 随 `NasDocImageDvo` 直接下发（`/Images` 条目） | 地点分组（按 `location`）、详情地址与坐标、跳转地点分组 |
| 人脸识别 | UltraFace 检测 + ArcFace 512 维特征，余弦相似度 ≥ 0.6 自动聚类；`nas_doc_image_face` 存 `confidence`、`box_x/y/width/height`、`face_image` 裁剪图（160×160 WebP，质量 80，保留 Alpha；`nas/faces/{userCodes}/{image_id}_{n}.webp`，兼容并按需重编码存量 `.jpg`）；`nas_doc_image_face_group` 存 `namec`（可手动命名）、`qty`、`face_id`（默认展示人脸）、`cover`（未启用） | `/NasDocImageFaceGroup/Pages`、`/NasDocImageFaceGroup/Images`、`PUT /NasDocImageFaceGroup`（重命名 / 切换 `face_id`）、`GET /Api/NasFile/Face/{faceId}`（WebP 人脸裁剪图） | 人像分组头像（客户端按 `face_id` 拼 `/NasFile/Face/{faceId}`）、人物 chip、人脸框叠加（需补 `/NasDocImageFace/List`）；组内多张人脸默认展示 `face_id`，后续可人工切换 |
| 主色与画质 | `exif_json`（相机参数）、`width` / `height` / `ratio` / `format`、`color_count`、`handle` / `result` / `error_message`；`nas_doc_image_color(hex/name/percentage)` | `/Images` 条目随附主字段；`/NasDocImage/Pages` 支持 `colors`、`formats`、`ratios`、`from_size/to_size`、`prop/order` | 详情信息抽屉、解析中/失败角标、智能筛选 |
| 目录归属 | `dir_id`、`path` | 随 `NasDocImageDvo` 下发 | 「在远端目录中定位」，同时用于私密空间过滤 |

已确认的服务端能力边界（不改服务端即可实现的部分）：`/NasDocImage/Pages` 的 `SearchRequest` 已支持 `cat`（`sd` 拍摄日期 / `cd` 上传日期 / `md` 月份 / `tag`）、`cat_id`、`colors`、`formats`、`ratios`、`from_size`、`to_size`、`start_date`、`end_date`、`key`、`prop`、`order`；人脸方面支持分组重命名与 `face_id` 切换默认展示人脸，**不支持手动合并 / 拆分人脸分组**。

## 3. 现有代码问题（本次需一并修复）

`src/views/mobile/app/photo/AppPhotoAlbumsView.vue` 与 `AppPhotoImagesView.vue` 是从 Nas.Android 移植但未打通的半成品，原先在 `desktopNav.js`、`mobileNav.js`、`quickEntries.js` 全部注释禁用；预览阶段曾临时放开入口并加白名单 `app_request` 桥接，批次 1 已移除桥接、改为调用强类型 `photo*` 命令，**批次 3 已删除旧移植页并以双端独立的新相册页面替换**。原移植代码曾有两个真实 bug：

1. `openImages(row)` 把 `id: row.id` 传给 `/Images`，对自建相册是正确的，但对月份分组（本地源码口径）应为 `date` 记录 id，且演示服务端口径下需传 `date=<月份>`；`AppPhotoImagesView.vue` 统一传 `id` 导致在演示服务上取不到图。
2. `AppPhotoImagesView.vue` 用 `row.resId ?? row.id` 取图片标识，而服务端返回 `snake_case` 的 `res_id`，`row.resId` 恒为 undefined，最终退化到 `NasDocImageDvo.id`（分析记录主键），用于 Vf 预览 / 删除 / 分享会指向错误资源。

此外 `/NasAppPhotoHeader/Images` 只返回 `NasDocImageDvo`（`id` 为分析记录主键、`res_id` 为文件编号），不含 `detail.id`；「移出相册」须先查 `GET /NasAppPhotoDetail/List?header_id=` 反查关联明细再 `DELETE`，已封装为 `photo_album_remove_res`。批次 1 先将桌面端界面拆为独立实现，批次 3 已删除两端 `app/photo/` 旧移植页，改为两套独立界面；现相册界面归入 `views/desktop/app/photo/` 与 `views/mobile/app/photo/`（组件统一 `AppPhoto*.vue` 命名），互不引用 `.vue`。

## 4. 客户端设计

### 4.1 后端 Rust 层

- 已实现 `src-tauri/src/api/photo.rs`：强类型 DTO（`PhotoGroupItem`, `PhotoItem`, `PhotoAlbumDetail`, `PhotoSearchFilter`，自动标签复用 `file_meta::FileTagRef`）+ 请求函数（`photo_groups`, `photo_group_images`, `photo_all_images`, `photo_search`, `photo_album_*`, `photo_face_group_rename`, `photo_auto_tags`），统一经 `api.rs` 的 `get_query` / `post_json_ok` / `put_json_ok` / `delete_ok` 发请求，遵循脱敏与 `de` 兼容规则；`photo_auto_tags` 按 `res_id` 读 `/NasResFileTag/List` 并过滤 `source=2` 只读自动标签，不可用返回空数组。
- 新增 `src-tauri/src/commands/photo.rs`：`#[tauri::command] pub async fn` 薄封装，参数校验（`parse_i64`、名称非空与长度限制），返回 `AppResult<T>`；在 `lib.rs::invoke_handler` 注册。
- `src/api/index.js` 增加 `photo*` 封装并统一导出；**不实现**通用 `app_request` 任意路径转发。

### 4.2 共享逻辑层与双端界面隔离

**界面代码按端完全分开**：桌面端放 `src/views/desktop/app/photo/`，移动端放 `src/views/mobile/app/photo/`，文件统一以 `AppPhoto` 开头；各自实现网格、操作条、弹层与筛选面板，**禁止跨端 import `.vue` 视图**（`desktopNav.js` 不得引用 `views/mobile/**`，`mobileNav.js` 不得引用 `views/desktop/**`），也不在 `views/common/` 下放跨端共用界面。两端交互形态按平台独立设计：桌面用自适应列数网格 + 右键菜单 / `ScDialog` / `ScPopupMenu`，移动用 3~4 列网格 + `ScActionSheet` / `ScLoadMore` / `ScSwipeRow` / 长按。

**仅共享非界面逻辑**：

- 已实现 `src/composables/usePhotoLibrary.js`：分组 tab 切换、分页加载、URL 缓存 Map（`resId -> thumbUrl`）、按 `path` 排除私密空间兜底、选择态（`Set<resId>`）、`hidden` 本地隐藏、可扩展筛选参数 `emptyPhotoFilter()`（含远期 AI 字段 `similarTo` / `semanticQuery`）与跨页跳转意图 `photoIntent` / `requestLocationFilter` / `requestPersonGroup`；2.2 的双策略回退由后端完成，前端只传 `id` 与 `name/date`，地点分组携带 `locationId`（缺失时按 `location` 文本回退）。
- 已实现 `src/composables/usePhotoActions.js`：集中相册 CRUD、加入/移出相册、批量软删、设为壁纸的确认文案与调用，并提供 `photoParseStatus` / `parseExifFields` / `photoLocationText` 解析辅助，避免双端口径漂移。
- 共享范围还包括 Rust 契约层、`src/api/index.js`、i18n 文案、纯工具函数与状态模型（如 `appDetail.js`），这些均不是界面代码。

### 4.3 页面与导航

- `src/pageKeys.js` 已新增 `photoLibrary`（保留 `photo` / `photoImages` 常量不动，避免历史 key 冲突；`APP_PAGE_KEYS` 切到 `photoLibrary`）。
- 桌面 `src/desktopNav.js`：**不加入侧边菜单 `BASE_MENU_GROUPS`**，只在 `desktopPages` 注册 `photoLibrary`；`quickEntries.js` 的 `ALL_APP_ENTRIES` 以 `photoLibrary` 替换旧 `photo` 入口（首页 4×3 网格保持不变，通过「更多 → 全部应用」进入）。`mobileNav.js`：`MOBILE_PAGES` 注册 `photoLibrary`，首页分区 `extras` 通过 `APP_PAGE_KEYS` 自动包含。
- 双端页面结构一致：顶部分组 `ScTabs`（全部 / 月份 / 标签 / 分类 / 人像）+ 搜索 + 「筛选 / 选择 / 刷新 / 新建相册」操作 → 缩略图网格 → 底部选择操作条；点击照片进现有图片查看器，传入当前分组已加载列表作为翻页队列。
- 相册分组（分类）左滑（移动）/ 行尾菜单（桌面）提供「重命名 / 删除相册」；相册内照片长按或右键提供「移出相册 / 加入相册」。
- 管理动作矩阵（桌面用 `ScDialog` / `FileShareDialog`，移动用 `ScDialog` / `ScActionSheet`）：

| 动作 | 作用对象 | 接口 | 确认语义 |
| --- | --- | --- | --- |
| 查看 | 单张 | `remoteMediaUrl` + 现有 `ImageViewerView` | 无 |
| 加入相册 | 1~N 张 | `POST /NasAppPhotoDetail` | 选择目标相册，已存在项跳过并提示 |
| 移出相册 | 1~N 张 | `DELETE /NasAppPhotoDetail` | 仅解除相册关联，明确提示「不删除原文件」 |
| 批量选删 | 1~N 张 | `remoteDelete([resId])` | 确认框「移入回收站」，软删原文件 |
| 设为壁纸 | 单张 | `setWallpaper(resId, name)` | 桌面（及支持的平台）显示入口 |
| 分享 | 单张 | `remoteShareCreate` + 现有分享面板 | 桌面表单 / 移动系统分享 |

### 4.4 性能约束与缩略图接入

- 网格每页限制 30~50 张、`loading="lazy"`、URL Map 缓存（`resId -> thumbUrl / fullUrl`）；不一次并发解析整页地址，进入查看器时按 `resolveMediaEntries` 只预取当前项附近少量邻居。
- 遵守「不新增下载到本地再预览」的既有约定，不做本地缩略图落盘；缩略图必须由服务端 HTTP 端点提供。
- 网格优先 360px WebP 缩略图（`Vt`），按 30 张/页 + lazy 控制首屏流量；端点异常或 404 时逐项回退 `Df` 原图，两次失败才显示占位。
- 查看器始终用 `Df` 原图，保证放大查看清晰度并支持超大图片流式加载。

### 4.5 解析结果驱动的交互设计

按「分组入口 → 智能筛选 → 单张详情 → 人脸交互」四层递进，前三层零服务端改动，第四层视服务端补接口情况启用。

**1. 分组入口层**
- 「月份」增加**拍摄日期 / 上传日期**口径切换，默认拍摄日期。因 `/NasDocImageDate/Pages` 未过滤 `type`，优先改用 `/NasDocImage/GetListCat` 取已分类树，或由服务端补 `type` 参数。
- 「地点」分组（T7，已落地）：按 `nas_doc_image.location` 建表 `nas_doc_image_location`（Nas.Net DB Ver:19，`nas_doc_image.location_id` 外键），以 `raw_name` 稳定匹配后续解析结果，支持**按 `qty` 统计排名、自定义名称 `namec`、自定义封面 `cover_res_id`（0 时自动取组内最新照片）**；`location` 来自 GPS 逆地址解析的描述性位置（如「杭州西湖附近」），比 `city` 更适合按景区、商圈、区域归类。接口：`GET /Api/NasDocImageLocation/Pages`（按 `qty` 倒序，卡片带 `cover_res_id`）、`GET /Api/NasDocImageLocation/Images?id={location_id}`（兼容 `key` 回退到 `raw_name`/`namec`）、`PUT /Api/NasDocImageLocation`（改 `namec` 与 `cover_res_id`，`-1` 清除封面；不改 `raw_name`/`qty`）。`NasDocImageLocationHelper` 在分析完成/重置、图片增删与状态变更时维护计数，启动时 `Rebuild()` 幂等回填存量并校准 `qty` 与失效封面；**不做地图底图**，避免地图合规与额外依赖。
- 「人像」分组展示 `namec`（未命名显示「未命名人像 #n」）、`qty`、封面头像，支持重命名（服务端 `PUT /NasDocImageFaceGroup` 已有）。同一人可能识别出多张人脸，默认头像取分组 `face_id` 指向的那张，客户端按 `face_id` 拼 `GET /Api/NasFile/Face/{faceId}`；后续可人工修改 `face_id` 切换默认展示人脸，`cover` 字段暂不启用。
- 「标签」分组展示文件级 TAG 字典（`nas_res_tag`），点击进该标签下的图片网格（`kind=41`）；新建/重命名/删除字典与给照片打标签统一调用 `docs/spec/file-metadata/spec.md` 定义的**本端**文件级元数据界面组件（桌面 `views/desktop/file/`、移动 `views/mobile/file/`），各端只维护一套，不跨端共用。

**2. 智能筛选层（T6，零服务端改动）**
- 在「全部」加筛选面板，直接映射 `/NasDocImage/Pages` 现成参数：日期范围、主色、比例、格式、文件大小区间、文件名关键字、排序；人物筛选由 `/NasDocImageFaceGroup/Images` 取 `res_id` 集合做交集。
- 网格角标显示 `handle != Done` / `result == Failure` 的「解析中 / 解析失败」状态，让用户感知后台异步队列进度。

**3. 单张详情层（T6）**
- 照片信息在相册中以独立对话框展示、在查看器中以右侧信息侧栏的「信息」TAB 展示：拍摄时间（标注来自 EXIF 还是文件时间）、省市与详细地址、经纬度、EXIF 信息（解析 `exif_json` 全部标量字段，无数据时显示空态）、尺寸 / 比例 / 格式 / 大小、主色色板、文件路径（由 Nas.Net `ImageAlbumHelper.FillFileInfoAsync()` 按 `res_id` 从 `nas_res_file.path` 回填虚拟路径，客户端「在远端目录中定位」按钮换行展示）。
- 两个高价值跳转：**点地点 → 跳「地点」Tab 下该 `location_id` 分组**（仅 `location` 非空时显示入口，优先用 `PhotoItem.locationId`，缺失时按原名回退）；**点人物 chip → 跳对应人像分组**；另用 `dir_id` 提供「在远端目录中定位」。
- 查看器信息侧栏按「信息 / 标签 / 备注 / AI（灰显占位）」分 TAB；桌面侧栏在 `.ip-body` 内与图片区并排、共用顶栏唯一关闭按钮，移动端侧栏去掉独立标题栏、TAB 行右侧保留唯一关闭按钮。标签 TAB 集成手动 TAG chip（可增删）与自动标签（只读，标注来源）；备注 TAB 只读展示当前备注 +「编辑备注」按钮，点击打开备注对话框，由对话框「保存」按钮确认落盘（取消/关闭丢弃草稿）。网格菜单与选择条则把「标签」「备注」拆成两项、分别打开独立弹层，批量打标时隐藏「已添加标签」列表、只展示输入与快速标签。

**4. 人脸交互层（T7，需服务端补接口）**
- 查看器加「人脸框叠加」开关：基于 `nas_doc_image_face` 的原图百分比 bounding box 画框，点击弹出「查看此人照片 / 命名 / 取消分组」；依赖服务端补 `GET /NasDocImageFace/List?image_id=`。
- 人像分组封面降级为组内代表照片 Vf 直链，或请服务端补齐 `cover` 赋值。
- 若需「误分人脸合并到另一人」，需 Nas.Net 补手动合并 / 拆分接口，首版不做。

**隐私口径**：人脸与定位属敏感信息，默认本地推理、不上传第三方；地点分组直接聚合后台 GPS 逆地址解析结果，无地图底图、不新增第三方服务。

## 5. 落地任务拆分

1. **T1 后端契约层**：`api/photo.rs` + `commands/photo.rs` + `lib.rs` 注册 + `src/api/index.js` 导出；`cargo test --lib` 覆盖 DTO 解析（字符串 Long、snake_case 别名）与分组回退策略。
2. **T2 共享逻辑与动作口径（已完成）**：`usePhotoLibrary.js`、`usePhotoActions.js`、`src/i18n/messages/photo/{zh-CN,zh-TW,en}.js`。网格组件不在 `views/common` 共用，由 T3 / T4 各端独立实现。
3. **T3 桌面页面与导航（已完成）**：`desktopNav.js`、`quickEntries.js`、`views/desktop/app/photo/` 下 `AppPhotoLibraryView.vue`、`PhotoGrid.vue`、`PhotoFilterPanel.vue` + 桌面 `FileMetaDialog` / `FileShareDialog`；照片信息对话框与内容已合并到 `views/common/PhotoInfoDialog.vue`、`PhotoInfoContent.vue` 双端共用；双端图片查看器加入「信息」按钮。
4. **T4 移动页面与导航（已完成）**：`mobileNav.js`、`views/mobile/app/photo/` 下 `AppPhotoLibraryView.vue`、`PhotoGrid.vue`、`PhotoFilterDialog.vue` + `ScActionSheet` / `ScLoadMore` / 长按动作；`PhotoInfoDialog` / `PhotoInfoContent` 复用 `views/common/` 公共组件。
5. **T5 联调与文档（待真机）**：`npm run tauri dev` 双端实测（分组切换、加入/移出、批量软删、分享、壁纸、私密空间排除、筛选与详情面板）、`npm run build`、`cargo check`、`cargo test --lib`；同步 `AGENTS.md`、`README.md`、`README.en.md`、`CHANGELOG.md`「未发布」。
6. **T6 智能筛选 + 照片详情面板（已完成）**：筛选面板映射 `/NasDocImage/Pages` 参数、解析中/失败角标、查看器「信息」抽屉（EXIF / GPS / 尺寸 / 人物数量 / 自动标签 / 目录定位）与地点、人物跳转（经 `photoIntent` 跨页传入）。
7. **T7 人脸框叠加 + 地点聚合**（地点聚合已完成）：`nas_doc_image_location` 表 + `NasDocImageLocationHelper` 计数维护与 Ver:19 升级回填，`NasDocImageLocationService` 支持统计、按 `id` 查图与 `PUT` 改名/改封面；客户端 `PhotoGroupKind::Location` + `photo.tab.location` 双端「地点」Tab，封面取 `coverResId`；人脸框叠加与误分合并仍待服务端接口。
8. **T8 文件级 TAG 通用能力**（见 `docs/spec/file-metadata/spec.md`）：服务端关联表与接口 → Rust `api/file_meta.rs` / `commands/file_meta.rs` → 桌面与移动**各自**的 `FileTagsEditor.vue` / `FileMetaDialog.vue` → 各端所有文件类型入口 → 相册标签分组切换数据源。
9. **T9 文件备注说明（本期与 T8 一起落地）**（见 `docs/spec/file-metadata/spec.md`）：独立元数据表与接口 → `file_remark_get/set` → 各端独立的 `FileRemarkEditor.vue` → 与同端 T8 共用 `FileMetaDialog.vue` 按 `mode` 分窗口、菜单各占一项。
10. **T10 可维护文件类型映射（前置）**（见 `docs/spec/file-metadata/spec.md` §7）：复用 `scm_res_ext`，服务端 `NasHelper` 查表优先 + 内置兜底、只读接口、存量 `kind` 重算；客户端去掉写死的后缀映射。

### 5.1 T0 服务端协同改造建议（按建议调整后的方案）

客户端不阻塞在服务端改造上：以下 4 项均可先由客户端降级策略兜底，服务端按优先级逐项落地后零改页面切换。

| 优先级 | 服务端改造 | 具体口径 | 客户端现状 / 切换方式 |
| --- | --- | --- | --- |
| P0 | 缩略图 HTTP 端点 + 尺寸/格式（**已落地**） | `NasFileController` 新增 `GET /Api/NasFile/Vt/{id}`（`.webp` → 按需重生成 `.webp` → 存量 `.jpg/.png` → 回退 `Vf`）；`ThumbnailConfig.ThumbSize = 360`、`ThumbQuality = 80`，`GenerateThumbnailInternal` 输出 WebP（保留 Alpha） | 双端网格 `photoThumbUrl` 走 `Vt`，加载失败逐项回退 `Df`；查看器始终 `Df` |
| P1 | 月份类型过滤 | `/NasDocImageDate/Pages` 增加 `type` 参数（1 拍摄月 / 2 上传月 / 3 创建月），或让客户端改用 `/NasDocImage/GetListCat` 已分类树 | 首版优先走 `GetListCat`，避免拍摄月与上传月混排 |
| P1 | 人脸框列表接口 | 新增 `GET /NasDocImageFace/List?image_id=`，返回 `box_x/y/width/height`、`confidence`、`face_group_id`、`namec` | 首版不画框，仅在详情抽屉显示人物 chip |
| P2 | 人脸分组封面赋值 | `NasDocImageFaceGroupDao.cover` 在当前写入路径从未赋值，补为组内代表人脸 `face_image` 或代表照片 Vf 路径 | 首版降级为组内首张照片 Vf 直链 |
| P2 | 人脸合并 / 拆分（可选） | 服务端仅支持分组重命名，误分无法自助修复；补手动合并 / 移出分组接口 | 首版不提供入口 |
| **P0** | **文件级 TAG 关联表与接口**（T8，**已落地**） | 复用已有 `nas_res_tag` 字典，新增 `nas_res_file_tag(res_id, tag_id, source)` 表（DB Ver:18）与 `GET /List`、`GET /Files`、`POST`、`DELETE /Api/NasResFileTag`；维护 `qty`；删除标签时清理关联；按标签查文件排除私密与已删文件 | 客户端契约与双端 UI 已就绪，能力探测通过自动显示打标入口 |
| **P0** | **文件备注表与接口**（T9，**已落地**） | 新增独立表 `nas_res_file_meta(res_id, remark)`（DB Ver:18）与 `GET/PUT /Api/NasResFileMeta`；**不改 `nas_res_file` 主表**，避免影响 `ver` 与同步语义 | 与 T8 共用 `FileMetaDialog.vue` 但按 `mode` 分窗口、菜单各占一项，能力探测通过自动启用 |
| **P0** | **`scm_res_ext` 接入与类型重算**（T10 依赖） | `NasHelper` 改为查表优先 + 内置兜底 + 缓存；开放 `GET /Api/ScmResExt/List`；提供存量 `nas_res_file.kind` 重算动作（详见 `docs/spec/file-metadata/nas-net-t0-res-ext.md`） | 客户端拉规则表替换写死的后缀映射，`kind=41` 口径不变 |

## 6. 风险与待联调项

- **演示服务与本地源码协议差异**（见 2.2）：以目标服务端实测为准，回退策略兜底；联调时确认 4 组 `/Images` 首选参数。
- **写接口未在演示服务验证**：为避免污染演示数据，本次只做只读探测；`POST/PUT/DELETE` 需在自有服务端或专用测试账号上按 2.3 逐条验证。
- **服务端 `qty` 计数缺陷**（见 2.3）：相册卡片数量以实际图片列表为准，不依赖 `qty`。
- **私密空间排除口径**：基于路径空间段过滤，若用户自定义目录名含 `Secret` 需补充更严格的空间判定（可结合 `NasResFile` 空间前缀）。
- **存量缩略图按访问渐进迁移**（见 2.4）：旧 `.jpg` / `.png` 不会被改后缀或优先沿用，首次访问 `Vt` 或重跑图片分析时从原图重编码为 360px WebP 并原子落盘到 `thumbs/{userCodes}/{bucket}/`，同时精确删除用户分桶根与全局根下同 `res_id` 的旧 `.webp` / `.jpg` / `.png`；若需一次性清理旧文件，可重跑图片分析或删除 `thumbs/*.jpg`、`thumbs/*.png`、`thumbs/*.webp` 与 `thumbs/{userCodes}/*.webp/.jpg/.png`（二级桶位于 `thumbs/{userCodes}/{bucket}/` 子目录，不受根目录通配符影响）。人脸裁剪图与过滤规则同样兼容存量扁平目录（规则首次读取自动迁移，人脸在重置/重新分析时删除旧图）。
- **数据模型外键口径备忘（2026-12-27 确认，维持现状）**：`nas_app_photo_detail` 存 `header_id + res_id`，`res_id` 指向 `nas_res_file.id`（**不是** `nas_doc_image.id`，表中无 `image_id` 字段）。`nas_doc_image.res_id` 同样指向 `nas_res_file.id`，其主键 `id` 才是 `image_id`，下游分析表 `nas_doc_image_color/face/tag` 才用 `image_id` 关联。`nas_doc_image.res_id` 仅有普通索引 `IDX_NAS_DOC_IMAGE_RES_ID`，无唯一约束（业务上按 `res_id` 1:1 查/建）。此前 `NasAppPhotoHeaderService.GetImagesAsync` 以 `nas_doc_image` 为源，导致未分析照片加入相册后不显示；现已改为以 `nas_res_file` 为源左补 `nas_doc_image` 解析字段，未分析照片也能显示（`id=0`、`handle=Done`、`result=None`），无需改 `photo_detail` 外键。
- **写接口字段命名口径（2026-12-27 修复）**：Scm.Net / Nas.Net 动态 WebApi 的 DTO 均为 snake_case（`header_id`、`res_id`、`tag_id` 等），且 MVC 未启用 camelCase↔下划线映射（`NewtonJsonSetup` 未设 `ContractResolver`）。客户端 POST/PUT 请求体必须原样发送下划线键，禁止对含下划线字段的结构体加 `#[serde(rename_all = "camelCase")]`——否则 `headerId`/`resId` 会被绑定为 0，静默写入 `nas_app_photo_detail(header_id=0, res_id=0)` 并使重复加入误报「已存在」，目标相册却无变化。已修正 `AlbumAdd`、`FileTagBody`、`FileRemarkBody`、`ShareCreateBody`，并在 `NasAppPhotoDetailService.AddAsync` 增加 `header_id <= 0 || res_id <= 0` 校验。存量脏数据可清理：`DELETE FROM nas_app_photo_detail WHERE header_id <= 0 OR res_id <= 0;`。2026-12-28 起该口径升级为完整网络传输层 snake_case 约定（含查询参数），见 `docs/spec/api-snake-case-contract.md` 与后端改进计划 IMP-03。
- **多语言错误状态口径（2026-12-27 约定，完整契约见 `docs/spec/api-state-contract.md`）**：服务端不向多语言客户端返回中文提示，`code` 收敛为成功/失败二元标记（200 / 1000），`state` 为唯一业务语义载体；统一抛 `BusinessException(NasApiState.Xxx)`（`Scm.Net` 已将 `StateBusinessException` 合并入 `BusinessException`，按 `api.state.` 前缀自动填 `State`），保留鉴权键 `api.state.unauthorized` / `api.state.forbidden` 由客户端识别为登录态失效。客户端 `ApiEnvelope.state` / `AppError.state` 透传状态键，`errorText()` 按 `src/i18n/messages/common/` 三语渲染；相册相关 4 个服务（`PhotoDetail` / `PhotoHeader` / `DocImageFaceGroup` / `ResTag`）已完成状态化改造。当前 `Nas.Net/Libs/net11.0` 预编译 DLL 尚无 `State` 字段，故由 `Message` 兼容承载状态键，DLL 对齐后自动升级；历史中文异常与 `code = 401/403` 仅作旧服务端兼容回退。后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md` IMP-01。
- **月份类型混排**（见 2.6）：`/NasDocImageDate/Pages` 未按 `type` 过滤，拍摄月与上传月会混在一起，需改用 `/NasDocImage/GetListCat` 或请服务端补 `type` 参数。
- **人脸封面与手动合并缺失**（见 2.6）：`NasDocImageFaceGroupDao.cover` 从未赋值，且服务端仅支持分组重命名，不支持合并/拆分人脸；客户端需降级展示，误分场景暂无法自助修复。
- **桌面弹层显隐绑定踩坑**：`ScDialog` / `ScFullscreenDialog` / `ScActionSheet` 等统一用 `defineModel("open")`，必须用 `v-model:open` 或 `:open` + `@update:open`；误写 `v-model="open"` 会绑到 `modelValue`，点击按钮后弹窗静默不显示（无报错）。公共 `PhotoInfoDialog.vue` 与桌面 `FileMetaDialog.vue` 曾因此导致预览器「照片信息 / 标签与备注」按钮无响应，已修正；桌面 `ImageViewerView.vue::toItem` 同步保留原始解析字段（`exifJson` / `shootTime` / `city` / `faceCount` 等）供信息弹窗展示。

## 7. 远期 AI 能力规划（短期不实现）

### 7.1 现有基座盘点

`Nas.Net` 已具备本地 AI 推理骨架，后续扩展可复用而非另起炉灶：

- **推理引擎**：`Nas.Image` 引用 `Microsoft.ML.OnnxRuntime`，模型放 `Nas.Net/data/models/`（`version-RFB-640.onnx` 人脸检测、`arcfaceresnet100-11-int8.onnx` 512 维人脸特征），跨平台原生库齐备（win/linux/macOS/arm64）。
- **向量能力**：`nas_doc_image_face.feature_vector` 已以 BLOB 存 512 维 float，并用余弦相似度 ≥ 0.6 做自动聚类；这套「嵌入 → 存储 → 相似度检索」范式可直接推广到整图。
- **异步任务**：`ImageAnalysisBackgroundService` 已有队列、去重、失败状态（`handle` / `result` / `error_message`）与可开关配置。
- **客户端定位**：Nas.App 是薄客户端（Rust 仅做 HTTP 协议封装），不承载模型推理；所有 AI 能力应由服务端提供接口，客户端只消费结果。

### 7.2 能力分层与价值

| 层级 | 能力 | 依赖模型 / 技术 | 交互入口 | 成本 / 价值 |
| --- | --- | --- | --- | --- |
| **L1 检索增强**（优先） | **以图搜图 / 相似照片** | CLIP / MobileCLIP 整图嵌入（512 维），复用余弦相似度检索 | 查看器「找相似」、详情「相似照片」网格 | 低（复用现有向量范式）；高价值 |
| | **语义搜索** | 多语言 / 中文 CLIP 双塔（文本 ↔ 图像对齐），支持「海边日落」「生日蛋糕」 | 搜索框切「语义」模式 | 中；高价值，中文需选支持中文的模型 |
| | **重复 / 近似照片检测** | pHash / dHash + 嵌入聚类 | 分组 Tab「重复照片」，按组择优保留、批量清理 | 低；释放空间效果直接 |
| **L2 理解与结构化** | **自动场景 / 物体标签** | CLIP zero-shot 或轻量分类器，写入文件级 `nas_res_file_tag`（`source = 2` 自动） | 丰富「标签」分组，补强人工标签 | 中；与手动 TAG 共用一套字典，不另建体系 |
| | **OCR 文字识别** | PP-OCR / RapidOCR（ONNX） | 搜图中文字、票据/证件照片归类 | 中；中文场景价值高 |
| | **照片质量 / 构图评分** | 清晰度、曝光、模糊检测 + 轻量美学模型 | 「精选照片」分组、重复组择优建议 | 低~中；辅助整理 |
| | **无 GPS 照片地点补全** | 地理定位模型（GeoCLIP 类）粗判景点 / 区域 | 补全「地点」分组空值，标注「AI 推测」 | 高；精度有限，需与真实 GPS 区分 |
| **L3 生成与高级处理** | **自然语言相册助手** | VLM 生成标题 / 描述 / 回忆故事，按「人 + 地 + 时间」自动建相册 | 对话框式整理建议、年度回忆 | 高；需本地大模型或显式接入云模型 |
| | **智能整理建议** | 嵌入聚类 + 规则 + VLM | 自动相册命名、人物命名建议、清理建议（仅建议不自动删） | 中~高；须用户逐条确认 |
| | **图片增强 / 修复** | Real-ESRGAN / GFPGAN（ONNX）超分、去噪、老照片修复 | 查看器「增强」导出派生文件 | 高算力；**只输出新文件，绝不覆盖原图** |

### 7.3 架构与数据预留（本期零成本做掉）

1. **独立向量表**：新建 `nas_doc_image_embedding(res_id, model_name, dim, vector BLOB, version, update_time)`，与 `nas_doc_image` 通过 `res_id` 关联；模型升级后按 `version` 增量重算，不污染原分析表。人脸 `feature_vector` 可逐步迁到同一套向量管理。
2. **检索规模**：SQLite 内存内余弦相似度暴力检索在万级照片可接受；十万级再引入 `sqlite-vec` / USearch，接口签名保持一致，客户端无感。
3. **缩略图即推理输入**：T0 落地的 320~400px 缩略图可直接作为 CLIP / OCR / 分类模型输入，避免解码几十 MB 原图；后台队列按模型分级排队并限流。
4. **客户端参数抽象（已落地）**：`usePhotoLibrary.js` 的 `emptyPhotoFilter()` 已包含 `similarTo` / `semanticQuery` 预留字段，后续新增 `duplicateOnly`、`qualityMin` 等时只加参数与后端命令，不改页面骨架；筛选面板预留对应入口位（短期不渲染）。
5. **设置位预留**：设置中预留「AI 分析开关 / 仅本机模型 / 隐私模式」，为 L3 的云模型授权留位置；AI 自动标签与 AI 生成备注分别复用 T8 的 `nas_res_file_tag(source=2)` 与 T9 的 `nas_res_file_meta.remark`，不新建第二套元数据表（详见 `docs/spec/file-metadata/spec.md` §6）。

### 7.4 隐私与算力边界（硬约束）

- **默认本地推理**：人脸、定位、照片内容属敏感信息，所有模型默认跑在用户自己的 Nas.Net 服务端（复用 ONNX Runtime + `data/models/`），**不上传第三方云**。
- **云模型需显式授权**：若未来接入外部 VLM，必须在设置中显式开启并二次确认，且提供「仅发送缩略图 / 脱敏后发送」选项；默认关闭。
- **不自动执行破坏性操作**：AI 只做「建议 / 标记 / 生成派生文件」，不得自动删除、移动或覆盖原文件；所有整理动作由用户确认。
- **算力预算**：后台异步队列支持按模型开关、CPU 限流、可选 GPU（DirectML / CUDA），避免影响 NAS 主服务；分析失败保留 `error_message` 供前端角标展示。

### 7.5 演进节奏（不在 T1~T7 范围）

- **阶段 A 基座**：T0 缩略图端点 + 向量表与模型管理 + 后台队列扩展。
- **阶段 B 检索**：以图搜图 → 语义搜索 → 重复照片。
- **阶段 C 理解**：自动标签 → OCR → 质量评分 → 地点补全。
- **阶段 D 生成**：相册助手 / 回忆故事 + 智能整理建议；图片增强按需单独排期。

每阶段以「服务端接口 + 客户端单一入口」交付，沿用 `api/photo.rs` 强类型 DTO 约定，保持与现有相册一致。
