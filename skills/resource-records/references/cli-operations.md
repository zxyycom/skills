# Resource Records 命令契约

本文负责查询、验真与索引维护。写库请求见 [YAML batch](batch-requests.md)，可复制的流程见[隔离示例](examples.md)。`resource-records` 指 [skill 入口](../SKILL.md)所述的同版程序；`--help` 列出日常与维护参数。程序、接口或适配器缺失时报告缺口，不自动安装、回退或改走其他库。

## 绑定目标和授权

| 适配器 | 目标参数 | 权威记录及前置 |
| --- | --- | --- |
| Markdown（默认，也可显式指定 `--adapter markdown`） | `--root <工作区>`，默认当前目录；`--resources-dir <相对路径>`，默认 `resources`。 | 从该目录读取 `resource-index.json`，按需回读 `records/` 中的源卡。列表及关系是索引投影，不自动扫描索引未收录的卡。 |
| Eagle | `--adapter eagle --library <库目录> --library-id <库ID>`；可加 `--index-cache-dir <库外本地目录>`。 | Eagle V4 必须已打开指定库，官方 MCP Server 插件的本机服务须可用。程序核对活跃物理路径与库记录的 ID；路径、ID 缺一不可。仅 YAML 静态预检不需要打开库。 |

Markdown 的 `--library` 也能绑定工作区目录，但不要与 `--root` 同传；示例统一用 `--root`。Markdown 的自定库 ID 是调用方为该路径声明的标识，不是源卡对库身份的独立担保。

查询不修改库，但 Eagle 会写本机索引副本，`fetch` 可写文件缓存。分别确认读取目标和输出目录。库写入须授权到目标、动作、对象及恢复范围；同一库只有一个写入方，不与旧写入器交替写。隔离试跑用独立库与库外缓存。

### Eagle 当前索引

使用固定 ID 读取时，除上表的库路径和库 ID 外，还须在启动 CLI 的进程环境中设置 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID`，值为库维护方确认的 **Eagle 索引条目 ID**，不是库 ID 或索引修订号。未设置时，只走历史索引的兼容读取，不会自动发现固定索引，也不能据此执行旧式发布或改库。

固定 ID 路径读取整份当前索引，校验库身份、索引身份和完整性后才更新库外本机副本；本次查询使用同一份已校验内容。索引缺失、身份有歧义或有限重试后仍无法刷新时明确报错，保留原来的好缓存，不以旧缓存冒充本次结果。刷新对库只读，不创建或修复索引，不扫描旧候选索引。

首次准备由库维护方单独处理：核对实际活动库、绑定 ID 和唯一的固定索引条目。不要把日常查询当作准备或迁移入口；维护命令以同版帮助为准。

### Eagle 写入启用门槛

默认不启用。启用前须在获准的隔离库核对：同版 CLI 与后台插件替换完整索引后，新进程能按**同一 ID**读到预期整文件摘要；刷新失败时查询报错且原好缓存未变；Eagle 实际收到不存在的源文件并报失败时，独立读端仍能按原 ID 取回旧索引且 SHA-256 不变。最后一项只在独立隔离试验路径验证；普通服务不接受路径或缺源注入。CLI 预检拒绝不算测到 SDK 失败，也不证明断电持久性。未满足启用条件就不配置日常写入。

### 绑定 Windows 后台伴随插件

1. 获准后，由库维护方核对活动库、逻辑库 ID 与已存在的合法固定索引条目 ID；为同一 Windows 用户准备一处私有、本机、库外的专用信箱目录。不得与不受信任的用户或进程共享信箱写权限。后台插件不负责创建初始索引。
2. 在 `%LOCALAPPDATA%\resource-records\eagle-fixed-index-service.json` 保存以下 UTF-8 配置（替换示例值），然后用 Eagle 的开发插件加载功能选择同一候选中的 `tools/record-cli/eagle-fixed-index-service` 目录（`manifest.json`，插件 ID `ZRRXFIXEDSV01`）。这份独立绑定由维护方填写，不从 CLI 请求复制。插件以后台模式运行，未配置时不启用；更换绑定需要重新加载，不复用旧信箱。

   ```json
   {
     "library": "D:/sandbox/approved-assets.library",
     "libraryId": "approved-assets",
     "itemId": "EXAMPLEFIXEDID",
     "mailbox": "D:/sandbox/private-eagle-mailbox"
   }
   ```

3. 仅在获准的 CLI 进程设置 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 和 `RESOURCE_RECORDS_EAGLE_SERVICE_DIR`，分别使用上面的 `itemId` 和 `mailbox`。按原命令 `resource-records batch --request-file request.yaml --apply --adapter eagle --library <同一库目录> --library-id <同一逻辑库ID>` 执行，普通写入不逐次点击。未启用、错绑或未应答时在导入前拒绝。不要同时设置隔离试验变量。

保持单一写方，**从调用前到独立回读完成都不要切库或并行编辑**。活动库检查与官方 `item_add` 不是一个原子操作，CLI 不锁住 Eagle 的跨请求切库。结果未知先按同一 ID 和完整摘要只读对账，不重放。暂停时先停止提交并撤走本机绑定文件；若插件仍驻留，恢复字节相同的原配置便可恢复接单。持久停用应在 Eagle 中禁用新插件，并清除 CLI 的服务目录变量。已经发给 SDK 的调用不能撤销，须独立回读。信箱中的交接文件不是恢复日志，不能重用；历史索引与素材不清理。

## show：列表、筛选、搜索、详情

| 任务 | 参数 |
| --- | --- |
| 浏览候选 | `show`，可加 `--collection ID [--descendants]`、`--kind collection` 或 `--kind resource`、重复的 `--tag TAG`、`--slot SLOT` 及 `--offset N --limit N`。多个条件取交集，多个标签必须全部精确匹配。 |
| 按线索查找 | `show --query TEXT` 可与候选筛选组合。关键词按忽略大小写的字面子串匹配，不是模糊搜索。Markdown 可加 `--body`，额外查索引覆盖且通过筛选的源卡正文。 |
| 核对一个候选 | `show ID` 查记录；`show 'ID@VERSION[/MEMBER]'` 查指定版本或成员（方括号内表示可选部分）。不要同时传列表、筛选或搜索参数。将查询返回的确切引用原样传给接受该粒度的命令或 YAML 字段，不手工改写分隔符，也不把整版引用当作指定主文件。 |

- 结果 `records` 是候选摘要，`hits` 中的 `id`、`ref` 和 `fields` 说明具体命中；无关键词时 `fields` 为空，不支持反推命中原因。按记录 ID 排序，`offset` 默认 0、`limit` 默认 50；分页单位是记录而不是 `hits` 中的版本或成员。看 `total` 与 `truncated` 判断是否需下一页。机器结果的 `coverage` 为 `index` 或 `index-and-markdown-body`。
- 索引搜索覆盖其投影的 ID、标题、标签、集合、用途、版本、成员以及有值的文件名。Eagle 的 `title` 与 `filename` 分别匹配；旧记录未保存标题时不会拿文件名或显示名补标题。Markdown 还匹配卡片结构中的索引字符串值，例如已登记的逻辑入口路径；`--body` 不递归搜索目录或被引用文档。Eagle 不支持正文搜索，`--body` 会拒绝；只在备注、未索引文件名或未登记 Eagle 条目里的线索不属于索引查询覆盖。不能把拒绝、工具不可用、索引过期或仅查了第一页说成“没有资源”。报告实际适配器、范围和未覆盖线索；必要时在授权内补查已知 ID 或权威来源。
- Markdown 的 `--slot` 匹配声明该 slot 的集合；Eagle 匹配索引投影中的用途值，不表示项目选用。Markdown 的 `--brief` 与 `--tree` 是互斥的文本视图，`--json` 仍返回机器结果；树中的上下文祖先不计入分页命中。Eagle 拒绝这两个视图。
- Markdown 候选的 `freshness: unchecked` 不证明源卡未变；详情回读可见 `record`、`body`、`selected`、`sourcePath`、`sourceRevision`、`indexedSourceRevision` 与 `freshness`。Eagle 详情包含 `resource`、`relations`，有确切引用时含 `selected`。查询 JSON 还附 `adapter`、`libraryId` 和 `revision`；核对目标、版本、成员和证据后才交付候选；项目正式选用另见[组织与选择](organization.md)。

## trace：按方向追溯同一修订

`trace 'ID@VERSION[/MEMBER]'`，集合可用其 ID。不以裸资源 ID 猜测版本。默认 `--direction upstream`；`downstream` 反查使用者，`both` 从同一锚点分别走两向。默认只查 `input`、`preview-of`、`version-parent`。显式重复指定 `--type` 时，只查指定类型：

| 类型 | 正向含义（upstream） |
| --- | --- |
| `input` / `reference` | 输出到实际输入 / 普通参考。 |
| `preview-of` / `version-parent` | 预览到源文件 / 本版到制作前序。 |
| `member` / `selection` | 图包成员到目标文件 / 集合到明确选用的目标。 |
| `collection` / `parent` | 资源到集合 / 子集合到父集合。 |

类型可作为筛选，不保证两适配器都有对应边。若关系类型不在此表，不因 YAML 接受该类型就假定 `trace --type` 也接受；改读已知资源详情并报告覆盖。深度、节点、边上限分别用 `--depth`、`--max-nodes`、`--max-edges`，默认 1、100、200，均须为正整数。结果包含 `anchor`、`resolvedAnchor`、`direction`、`edges`、`nodes`、`limits`、`truncated` 和 `unexpandedTerminals`。边返回方向深度（`upstreamDepth` / `downstreamDepth`）和 `direct`，按实际 `type`、`evidence`、`terminal` 解释；具备 `role`、`order` 的边按这两项核对输入角色与顺序；未知或证据终点不算已登记依赖。图包成员在未显式查 `member` 边时可解析到确切目标；不要把别名解释成另一份原件。上限命中或存在未展开终点时不能宣称全图完整。

## fetch：取得一个确切文件

`fetch 'ID@VERSION[/MEMBER]' --cache-dir <本地目录>` 只取一个原件。单一文件版本可省略成员；多文件版本或图包选具体成员，逻辑入口不是可取件文件。Markdown 要求目标源卡与索引指纹匹配、目标有已登记 SHA-256 和唯一工作区位置；不会猜测外部保管路径。Eagle 从绑定库的记录定位对象，缓存未命中时通过 Eagle 提供的原件读取，不拿缩略图代替。

用库外目录；CLI 验证缓存已有内容，坏缓存不覆盖。新副本验证后才发布。回执中的 `adapter`、`libraryId`、`revision`、`ref`、`path`、`sha256`、`cacheStatus` 和 `hit` 用于核对目标及副本；不要根据文件名猜下载成功。缓存命中证明这份副本的指纹匹配，不证明本次从源重新取件或原件有备份。错库、目标不明确、原件不可验真或缓存损坏时停止交付，报告具体失败；不要覆盖受损副本或改用不确定的文件。

## 显式维护、恢复与旧归档

- **Markdown 索引：** `maintenance check-index --root <工作区>` 对照源卡和派生索引，只读。经针对该索引的维护授权，执行 `maintenance rebuild-index --root <工作区> --apply`，只是从有效源卡重建派生索引；再运行检查和详情回读。不要手改索引，也不要在普通查询失败时顺便重建。找不到可用程序或索引时，可在获准范围内直接读 Markdown；明确实际读到哪些源卡，不能等同于全索引查询或媒体验真。
- **旧归档：** 顶层 `list`、`search`、`check`、`sync-index` 属于旧版。需要维护旧卡时走使用项目固定的旧程序；旧程序成功不证明新版库已登记。

## 机器输出

建议自动化传 `--json`。读取退出码以及 stdout 的 `{version, command, ok, result, diagnostics}` 或失败 envelope 的 `error`；批次停止还必须读取逐项状态与原因。批次停止时 `ok: false`、`error.code: batch-stopped`，仍可同时有 `result`。退出码 0 表示命令成功，1 表示执行失败或停止，2 表示参数错误。帮助及程序版本是文本；协议 `version` 不是程序版本或 Markdown schemaVersion。stdout 丢失不等于没有写入，按操作的回读证据核对。
