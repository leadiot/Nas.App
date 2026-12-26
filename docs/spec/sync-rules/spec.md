# 同步目录规则表规格说明

## 背景

现有同步目录的 include/exclude 配置以 8 个定长字段存放在 `nas_cfg_folder`（`src-tauri/src/db/entities.rs:84`），前端是单行输入框，规则较多时无法维护；保存端把规则编码为 JSON 数组写库（`src-tauri/src/commands/sync.rs:598`），过滤器却按分号明文解析（`src-tauri/src/sync/filter.rs:26`），且扩展名保存时带点、匹配时不带点，导致新保存的规则可能不生效。

本方案新增一张本地规则表，用有序规则列表统一表达包含 / 排除，支持大量规则、Git ignore 风格语法，修改后保存到本地表并在下一次调度读取时生效，并通过服务端备份支持换新设备恢复配置。

## 目标与边界

### 目标

- 规则数量不再受 1024 字符限制；
- 规则按目录独立配置，支持 `*`、`?`、`[abc]`、`**`、`!`、目录规则、锚定路径；
- 本地修改规则后保存到规则表，调度每轮重新读取，规则立即生效；已上传文件默认保持现状，不自动生成删除日志（人工频次仍由用户手动触发扫描）；
- 规则变化不会把已同步文件误判为本地删除；
- 服务端保存规则备份，新设备恢复目录时带回规则；
- 旧 include/exclude 配置迁移到规则表并清空旧字段，规则表成为唯一规则源。

### 非目标

- 不做多设备规则共享：规则只在配置它的设备生效；
- 不做服务端规则版本轮询或跨设备推送；
- 不做多设备并发编辑冲突处理；
- 不引入本地规则文件（`.nasignore`），也不监听文件变化；
- 不按单条规则做服务端增量同步，服务端只保存整份规则快照。

## 总体架构

```text
SyncFolderEditor 多行规则编辑
        │
        ▼
sync_rule_save 命令
        │
        ├─ 本地事务：替换 nas_sync_rule 行 + 递增 nas_cfg_folder.rules_version
        ├─ 规则写入本地表（不额外触发扫描，调度下轮读取即生效）
        └─ 立即调用服务端备份（失败标脏，联网后重试）
                     │
                     ▼
              服务端 nas_cfg_folder.rules / rules_version（仅备份）
```

- 本地 `nas_sync_rule` 是运行时唯一规则源；
- 本地 `nas_cfg_folder.rules_version` 是本地规则版本；
- 本地 `nas_cfg_folder.rules_backup_version` 是最近一次成功备份的服务端版本；
- `rules_version > rules_backup_version` 表示待备份；
- 服务端按 `folder_id` 保存整份规则快照，不区分单条规则的新增 / 修改。

## 数据模型

### `nas_sync_rule`（新增）

一行一条规则，按 `sort_order` 决定优先级（后匹配覆盖先匹配）。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | i64 | 主键，`db::next_id()` 生成 |
| `folder_id` | i64 | 所属同步目录 |
| `pattern` | String | 规则文本，可带 `!` 前缀 |
| `sort_order` | i32 | 顺序，值越大越后匹配 |
| `enabled` | i32 | 1 启用 / 0 禁用 |
| `create_time` | i64 | 创建时间（毫秒） |
| `update_time` | i64 | 更新时间（毫秒） |

索引：`(folder_id, sort_order)`。

### `nas_cfg_folder`（扩展）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `rules_version` | i64 | 本地规则版本，每次本地修改递增 |
| `rules_backup_version` | i64 | 最近成功备份到服务端的版本，默认 0 |

旧 `include_cats / include_exts / include_docs / include_dirs / exclude_cats / exclude_exts / exclude_docs / exclude_dirs` 字段在迁移后统一置空，`include_all` 固定为“是”：包含 / 排除语义全部由规则表表达，避免两套规则叠加。

DB 版本：`21 → 22`，在 `upgrade_schema` 增加 `if from < 22` 迁移块创建新表并补两列；数据迁移在事务提交后的 `ensure_schema` 中执行，保证旧库和已到 22 但未迁移过的库都能幂等补齐。

### 旧规则迁移

- 启动时遍历所有目录，把仍有旧字段的配置展开成有序规则并写入 `nas_sync_rule`，随后清空旧字段；
- 旧 `include_all = 否` 是白名单语义：生成 `*` 忽略全部文件、`!**/` 放回全部目录，再按旧分类 / 扩展名 / 文件名 / 目录逐项放行；旧排除项写在最后，保持“排除优先于包含”；
- 旧扩展名统一去掉前导点，旧目录规则转成结尾 `/` 的模式；
- 旧分类按 `kind_of` 的扩展名表展开为 `*.ext` 规则；
- `!` / `#` / `[]` / `\` 等旧字段中的字面量字符转义后再交给规则引擎；
- 迁移只写入一次：`rules_version` 递增，`rules_backup_version` 不动，由后台重试补备份；
- 编辑目录时 `sync_rule_list` 会先执行单目录迁移，确保编辑器看到的就是迁移后的规则；
- `sync_folder_save` 仍接受旧字段作为迁移输入（兼容移动端快捷添加预填的默认排除项），但入库与服务端配置一律写空；`sync_rule_save` / `restore_rules` 也会清空旧字段。

### 规则语法

采用 Git ignore 子集：

- 空行、`#` 注释；
- `!` 取反，后匹配的规则覆盖先匹配的规则；
- 父目录被排除后，子项不能被 `!` 救回；
- 结尾 `/` 只匹配目录；
- 开头 `/` 锚定同步根；
- `*`、`?`、`[abc]`；
- `**/foo` 任意目录、`abc/**` 子树全部、`a/**/b` 零层或多层目录；
- `\` 转义；
- 路径统一按 `/` 比较，大小写不敏感。

硬边界永远优先：`.nas`、点开头隐藏项、`lost+found`、符号链接 / FIFO / socket 等设备文件不受规则覆盖。

文件大小限制独立于规则文本，是“保留范围”而不是排除项：`min_size > 0` 时小于下限的文件不参与，`max_size > 0` 时大于上限的文件不参与，边界值包含；`0` 表示不启用该侧限制。

## 旧字段数据契约

旧字段曾出现“保存端写 JSON 数组、过滤器按分号明文解析”以及“扩展名带点保存、不带点匹配”的不一致。迁移时统一先尝试 JSON 数组解码，失败再回退分号 / 逗号 / 换行明文，并去掉扩展名前导点；单测覆盖保存路径同样的序列化结果。

## 规则引擎

- 新增 `src-tauri/src/sync/rules.rs`，手写 Git ignore 子集匹配，不引入 `globset` / `ignore` 依赖；
- 解析 `nas_sync_rule` 中有序、启用的规则，按出现顺序应用，后匹配覆盖先匹配；
- `Filter::from_folder()` 使用规则表；旧字段在启动 / 编辑 / 保存时已迁移并清空，不再叠加；
- 新增 `Filter::accepts_path(relative_path, is_dir, size)`，供台账删除判定复用。

## 防误删设计

`src-tauri/src/sync/local.rs:299` 的全量扫描会把“台账有、快照无”的路径判为本地删除。规则变化会让已同步文件从快照中消失，因此必须在删除判定中加豁免：

- 台账路径被当前规则拒绝时，跳过，不生成删除日志；
- 目录被排除时，其所有后代路径视为被排除；
- `reconcile_snapshot` 的 missing 判定同样处理；
- `src-tauri/src/sync/remote.rs:364` 的远端扫描补目录剪枝，和本地使用同一规则；
- 保留现有删除熔断作为第二道防线。

结果：

- 新排除的文件：不上传、不删除远端、保留台账；
- 取消排除后：文件重新进入候选集，按新增上传；
- 新包含的文件：正常进入同步。

## 生效时序

本地保存规则：

1. `sync_rule_save` 校验规则文本；
2. 本地事务替换 `nas_sync_rule` 全部行，`rules_version` 递增；
3. 因目录处于停止状态，不设置 `force_full`、不额外提交扫描；运行中的调度下轮或下次启动后首轮扫描都会重新读取规则；
4. 立即上传服务端备份；
5. 成功后把 `rules_backup_version` 写为新的 `rules_version`。

离线或备份失败：

1. 本地规则保存成功并立即生效，不回滚；
2. `rules_version > rules_backup_version` 保持脏状态；
3. 在应用启动、网络恢复、任一目录 tick 成功、用户再次保存时重试；
4. 可选 1 分钟兜底重试，只处理脏目录；
5. 成功后更新 `rules_backup_version`。

## 服务端备份契约

服务端只保存整份规则快照，不做单条规则 diff。

- 专用接口：`POST /NasFolder/Rules`；
- 请求字段：`folder_id`、`rules`、`rules_version`；
- 规则正文按 `folder_id` 写入 `{nas_dir}/rules/{folder_id}.txt`（UTF-8 无 BOM）；
- 版本存服务端 `nas_cfg_folder.rules_version`，不新增数据库 `rules` 字段；
- `GET /NasFolder/Folder` 从文件读取规则正文、从数据库读取版本，合成 `rules` / `rules_version` 返回，供新设备恢复。

请求示例：

```json
{
  "folder_id": 123,
  "rules": "**/node_modules/\n**/*.tmp\n!keep.tmp",
  "rules_version": 3
}
```

服务端判定：

- 校验 `folder_id` 属于当前终端；
- 数据库中无版本记录视为版本 0；
- `rules_version > storedVersion`：先原子写规则文件，再更新数据库版本；
- `rules_version <= storedVersion`：过期重试，忽略并返回当前版本与当前规则；
- 响应返回最终 `rules_version`，客户端据此更新 `rules_backup_version`。

对比依据：

- `folder_id` 决定是哪份规则；
- `rules_version` 决定新旧；
- 不用规则内容、本地 `id`、`sort_order` 或 `pattern` 作为身份。

## 恢复流程

`sync_folder_restore()`：

1. 从服务端读取 `rules` / `rules_version`；
2. 写入新设备的 `nas_sync_rule`；
3. 同时设置 `rules_version = rules_backup_version = server.rules_version`；
4. 新设备启动后直接读本地表，不依赖服务端。

## 命令与前端

新增命令：

- `sync_rule_list(folderId)`：返回多行规则文本；
- `sync_rule_save(folderId, text)`：校验、替换本地规则并尝试备份，不额外触发扫描；调度下轮读取即生效；
- `sync_rule_import(path)`：可选，读取用户选择的文本文件填入编辑器，不再运行时读取该文件。

均在 `src-tauri/src/lib.rs` 注册，在 `src/api/index.js` 导出。

前端 `SyncFolderEditor.vue`：

- 目录编辑页只保留 `basic / policy / rules` 三个标签页，规则页签标题为“过滤规则”；
- `<textarea>` 一行一条规则，规则页不再显示额外说明文字，语法提示由输入框占位符和规则助手承载；
- 新建目录的默认规则按“临时文件 / 日志 / 系统生成文件”分组，组名以 `#` 注释写入并随界面语言变化；
- 规则页工具栏提供“规则说明”弹窗（`ScDialog`），集中展示语法速查、匹配优先级、常用示例与注意事项；
- 规则助手通过 `ScDialog` 弹窗交互，支持“仅包含 / 仅排除” × “文件类型 / 扩展名 / 目录 / 文件名通配符”，生成后写入文本框并关闭弹窗；生成内容插入到光标处，未聚焦时追加到末尾；每个生成块带 `# 规则助手生成：…` 注释并用空行与已有规则分隔，已有空行与注释保留；仅包含块自带 `*` + `!**/` 前缀；
- 助手的文件类型覆盖图像 / 音频 / 视频 / 文本 / 代码 / 办公 / 归档 / 临时文件 / 日志 / 备份，常用扩展名列表在 `syncDefaults.js`，文本、代码、临时、日志、备份分开维护，后三类为助手专用枚举，仅用于生成规则，不改变服务端 `kind` 分类；
- 最小 / 最大文件大小与同步频次都用 `ScInputGroup` 拼合数值输入与单位 / 模式选择，换算逻辑不变；
- 可选“从文件导入”按钮，使用 `@tauri-apps/plugin-dialog` 的 `open`；
- 保存时先走 `syncFolderSave`，再调用 `sync_rule_save`；目录页只显示一条「配置与规则已保存」提示，规则备份状态通过 `saved` 事件传给列表页；
- 三语文案补齐到 `sync/{zh-CN,zh-TW,en}.js`。

同步文件快捷加规则（两端 `SyncView.vue`）：

- 桌面行尾按钮 / 移动端左滑「添加过滤规则」打开 `ScDialog`，用 `ScSegmented` 切换扩展名 / 文件名 / 路径 / 目录范围，目录行额外提供「任意层级同名目录 / 仅此目录」；
- 对话框还可勾选「同时删除远端文件」：
  - 删除：先调用 `sync_rule_delete_preview` 预览本次生成的规则命中数，二次确认后才写入规则并调用 `sync_rule_delete_matching` 批量入队 DELETE 日志；只删远端与台账，不碰本地；
  - 命中数 ≥ 100 强提示，> 5000 拒绝执行；目录命中只保留顶层目录，子孙台账项不重复入队，已有待处理 DELETE 的行跳过；
- 规则写入后立即生效（调度下轮读取），已上传文件默认保持现状；已有台账项由「同时删除远端文件」复选框决定是否入队删除，快捷规则窗口不再提交额外扫描。目录编辑页保存也不额外扫描。

日志来源与备注：

- `nas_log_file.source` 改为整数枚举：`1` 系统事件 / `2` 用户事件；可读说明写入 `remark`，不复用系统自用的 `message`；
- 规则删除日志 `source=2`，`remark="添加规则时删除：<rule>"`；列表展示本地化来源标签与备注；
- 增量策略目录仅对 `source=2` 的显式删除放行，系统自动删除仍跳过。

规则文本上限建议 256 KB 或 10000 行；解析错误直接报错，不静默丢弃规则。

## 实施步骤

1. 修复旧 include/exclude 数据契约并补测试。
2. 新增 `nas_sync_rule` 实体、DB 模块、索引，并完成 DB_VER 22（规则表）与 DB_VER 24（日志来源枚举 + remark）迁移。
3. 实现规则解析与匹配，接入 `Filter`。
4. 在删除判定与远端扫描中应用规则豁免，防止误删。
5. 新增命令与前端规则编辑器、三语文案。
6. 接入服务端备份 / 恢复与脏版本重试。
7. 旧 include/exclude 迁移到规则表并清空旧字段，前端移除旧编辑页。
8. 运行构建、Rust 检查与单元测试，整理手工回归项。

## 验收标准

- 规则数量超过旧字段上限仍能保存和生效；
- 修改规则后本设备下一次调度读取即使用新规则，已上传文件默认保持现状；
- 新排除文件不产生删除日志，取消排除后重新上传；
- 旧 include/exclude 配置迁移后旧字段清空，规则表行为与原配置一致；
- 在线保存规则后服务端可看到备份；
- 离线保存先生效，联网后自动补备；
- 新设备恢复目录后规则写入本地表并生效；
- `npm run build`、`cargo check`、`cargo test --lib` 通过；
- `npm run tauri dev` 手工回归通过。

## 风险与兜底

| 风险 | 兜底 |
| --- | --- |
| 旧库无新表 / 新列 | DB_VER 22 / 24 迁移幂等创建并回填 |
| 旧 include/exclude 字段未迁移 | 启动 / 读取规则 / 保存目录时按幂等流程迁移并清空 |
| 旧服务端无规则字段 | serde default 忽略，本地规则仍生效 |
| 规则写错导致大量文件被排除 | 删除豁免 + 删除熔断 |
| 备份失败 | 本地先生效，脏版本重试 |
| 规则太多拖慢扫描 | 保存时限制 256 KB / 10000 行，扫描时复用已解析的 `Filter` |
| 相册数据源没有文件系统根目录 | 规则表按目录 id 存储，不受路径影响 |
