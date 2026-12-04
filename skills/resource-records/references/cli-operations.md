# Resource Records 命令契约

本文负责同版原生 CLI 的目标绑定、查询、取件和维护入口；项目 wrapper 的参数与转发范围由各项目负责。编辑请求见 [YAML batch](batch-requests.md)，发布和恢复见 [Eagle 副本契约](eagle-write.md)。

## 绑定目标和授权

| 适配器 | 目标参数 | 权威记录及前置 |
| --- | --- | --- |
| Markdown（默认，也可显式指定 `--adapter markdown`） | `--root <工作区>`，默认当前目录；`--resources-dir <相对路径>`，默认 `resources`。 | 从该目录读取 `resource-index.json`，按需回读 `records/` 中的源卡。列表及关系是索引投影，不自动扫描索引未收录的卡。 |
| Eagle | `--adapter eagle --library <库绝对路径> --library-id <逻辑库ID> --index-path <库外主JSON绝对路径>`。 | 库外主 JSON 须匹配 `libraryId`；有 Eagle I/O 时另验活动库和相应权限。YAML 静态预检可不绑定。 |

Markdown 的 `--library` 也能绑定工作区目录，但不要与 `--root` 同传；示例统一用 `--root`。Markdown 的自定库 ID 是调用方为该路径声明的标识，不是源卡对库身份的独立担保。

查询不修改库。将主索引、媒体输入和 `fetch` 缓存分别置于 Eagle `.library` 之外；主索引不是缓存。`fetch` 目录不得与库重叠。写入须授权到目标、动作、对象和恢复范围。隔离试跑另用独立索引、缓存和目标。

### Eagle 当前索引

`--index-path` 绑定本机同库唯一的**可写主索引**：库外普通 JSON，父目录须已存在，内容是完整 schema v2 业务清单，不是 Eagle 固定项的外层信封。`show`、`trace`、绑定后的 `batch --preview` 和纯元数据 `batch --apply` 读这个文件，不需要 Eagle 在线或固定条目 ID。`fetch` 先从它解析确切引用；仅需要从 Eagle 读取时再连接服务。查询 JSON 的 `result.revision` 是主 JSON **原字节**的 SHA-256（含空白）。主 JSON 内的已提交业务回执可随索引版本化；本机绑定路径、凭据、工作态旁路回执和缓存分开保管。

`sync`、`restore` 和固定项维护另以该进程的 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 选择维护方核准的同库 **Eagle 固定条目 ID**，不是逻辑库 ID 或摘要。固定项保存发布快照；不会被日常查询自动拉取，也不是第二个编辑入口。主索引缺失或损坏先核对绑定；初装或换机从可信副本恢复请用[顶层 `restore`](eagle-write.md#显式发布与恢复)，不猜路径、不捡旧缓存或历史指针。`restore` 不覆盖无法解码的主 JSON。

缺有效的[正式 `title`](batch-requests.md#eagle-资源标题)时，由维护方核对可信来源，不用文件名或展示名补题。[业务清单 schema](eagle-version-index.schema.json)描述 v2 的形状，资源引用 `ID@v1` 的 `v1` 是资源版本，不是清单格式。遇到旧格式，见[迁移预演](#eagle-固定索引迁移)。

## Eagle 原生条目与未登记资源

1. **区分范围**：`show` 查本地主索引，手工拖入的普通条目未必已登记。资源 ID／确切引用与 Eagle 原生条目 ID 是不同身份；资源集合不等于 Eagle 文件夹。
2. **查询或操作原生字段**：使用 Eagle 官方 MCP Server 插件附带的 CLI 或 Eagle 界面，无需要求用户手工查找。先用 CLI 的 `list`、`help` 核对入口；`call` 需要 Eagle 和插件服务运行，再用 `get_app_info` 核实当前活动库是获准目标。用 `item_query`、`item_get`、`item_get_selected` 查条目和选区，`tag_get`、`folder_get` 查标签和文件夹。取得写授权后，按帮助使用 `item_add_tags`／`item_remove_tags` 和 `item_add_to_folders`／`item_remove_from_folders`；核对返回 JSON 的 `success`，进程退出码不足以证明成功。入口不可用时说明缺口。
3. **选择写入入口**：原生修改不更新索引、版本或关系。需要登记版本并导入原件时走 [YAML 登记](batch-requests.md#eagle-原件导入)；需要按固定副本更新受管条目时走[已发布展示](eagle-write.md#已发布展示)。未绑定的手工导入由 Eagle 原生管理，[中断导入对账](batch-requests.md#恢复与对账)不能凭同名或同摘要认领手工条目。

## show：列表、筛选、搜索、详情

| 任务 | 参数 |
| --- | --- |
| 浏览候选 | `show`，可加 `--collection ID [--descendants]`、`--kind collection` 或 `--kind resource`、重复的 `--tag TAG`、`--slot SLOT` 及 `--offset N --limit N`。多个条件取交集，多个标签必须全部精确匹配。 |
| 按线索查找 | `show --query TEXT` 可与候选筛选组合。关键词按忽略大小写的字面子串匹配，不是模糊搜索；正文覆盖见下方适配器说明。 |
| 核对一个候选 | `show ID` 查记录；`show 'ID@VERSION[/MEMBER]'` 查指定版本或成员（方括号内表示可选部分）。不要同时传列表、筛选或搜索参数。将查询返回的确切引用原样传给接受该粒度的命令或 YAML 字段，不手工改写分隔符，也不把整版引用当作指定主文件。 |

- 结果 `records` 是候选摘要，`hits` 中的 `id`、`ref` 和 `fields` 说明具体命中；无关键词时 `fields` 为空，不支持反推命中原因。按记录 ID 排序，`offset` 默认 0、`limit` 默认 50；分页单位是记录而不是 `hits` 中的版本或成员。看 `total` 与 `truncated` 判断是否需下一页。机器结果的 `coverage` 为 `index` 或 `index-and-markdown-body`。
- 索引搜索覆盖其投影的 ID、标题、标签、集合、用途、版本、成员以及有值的文件名。Eagle 的 `title`（资源名）与 `filename`（原件文件名）分别匹配。
- Eagle 用本次已校验索引的 `body` 匹配正文命中，`fields` 可同时标明 `body` 和命中的结构字段；不逐条读取原件或 Eagle 备注。加 `--body` 与默认查询等效，`coverage` 仍为 `index`。Markdown 还匹配卡片结构中的索引字符串值，例如逻辑入口路径；`--body` 另读当前源卡正文，不递归搜索目录或被引用文档。两种适配器的 `--body` 都须与 `--query` 一起使用。
- 仅在索引未收录的字段或条目中的线索不属于索引查询覆盖。不要把拒绝、工具不可用、索引过期或仅查了第一页说成“没有资源”；报告实际适配器、范围和未覆盖线索。
- Markdown 的 `--slot` 匹配声明该 slot 的集合；Eagle 匹配索引投影中的用途值，不表示项目选用。Markdown 的 `--brief` 与 `--tree` 是互斥的文本视图，`--json` 仍返回机器结果；树中的上下文祖先不计入分页命中。Eagle 拒绝这两个视图。
- 取确切引用：从 `result.hits[].ref` 读取命中的引用；需要选定文件时，用 ID 查详情，从 `result.references[]` 的 `ref`（版本）和 `members[]`（成员引用字符串）选取。Markdown 仅在源卡与索引一致时提供 `references`；`freshness: unchecked` 的候选需先回读源卡。Eagle 单文件版本也可返回 `/main` 成员；照用返回值。
- 查询 JSON 附 `adapter`、`libraryId` 和 `revision`。Markdown 详情用 `record`、`body`、`sourcePath`、`sourceRevision`、`indexedSourceRevision` 与 `freshness` 核对源卡；Eagle 详情用 `resource`、`relations` 核对库内记录。指定确切引用的详情另含 `selected`。项目正式选用另见[组织与选择](organization.md)。

查询 Eagle v2 的确切版本或成员时，`result.selected` 给出 `ref`、该版自有 `snapshot`、`parent`、`current`（未知时为 `null`）；单个原件或冻结别名还可回读其摘要。以所查版快照而非裸 ID 的摘要标题为准。共享媒体条目不合并不同版本；Eagle 注释是[人读展示](eagle-write.md#已发布展示)，版本事实仍以索引为准。

### Eagle 图包成员与选用

- **查成员**：索引中的一个版本可同时含 `file`（主文件）、`members`（自有成员）及 `pack`（有序冻结别名）。详情保留原件摘要和别名的 `id/target/sha256`；从 `references[].members` 选确切引用。别名指向原件，不另存副本，也不改变取件的逐字节验真。
- **查别名目标**：用 `trace <别名引用> --type member`。别名 ID 不与自有成员或保留的 `main` 冲突，必须锁到摘要匹配的确切原件，不能再指向别名。已有显式 `member` 边须与锁定目标相同，吻合则保留而不重复派生。存储分隔符 `#` 与 `/` 等价，但整版与 `/main` 是不同端点；端点或摘要冲突会拒绝索引或写入候选。
- **查集合选用**：用 `show <集合 ID>` 回读索引中的 `selections`；Eagle 不从此字段派生 `selection` 边，空追溯不能证明没有选用。

## trace：按方向追溯同一修订

`trace 'ID@VERSION[/MEMBER]'`，集合可用其 ID。不以裸资源 ID 猜测版本。默认 `--direction upstream`；`downstream` 反查使用者，`both` 从同一锚点分别走两向。默认只查 `input`、`preview-of`、`version-parent`。显式重复指定 `--type` 时，只查指定类型：

| 类型 | 正向含义（upstream） |
| --- | --- |
| `input` / `reference` | 输出到实际输入 / 普通参考。 |
| `preview-of` / `version-parent` | 预览到源文件 / 本版到制作前序。 |
| `member` / `selection` | 图包成员到目标文件 / 集合到明确选用的目标。 |
| `collection` / `parent` | 资源到集合 / 子集合到父集合。 |
| `evidence` | 资源到证据目标。 |

上表是可筛选类型，实际边取决于适配器与记录。用 `--depth`、`--max-nodes`、`--max-edges` 限定深度、节点数、边数，默认 1、100、200，均须为正整数。核对 `anchor`、`resolvedAnchor` 和 `direction`；`nodes` 是节点数，`truncated` 或 `unexpandedTerminals` 表明不能按完整图交付。

两种适配器均默认只从请求的确切引用开始。整版起点不会自动加入成员；直接指向整版的 `preview-of` 仍可从整版反查。只在起点为 `ID@VERSION` 时可加 `--include-members`，把该版的成员及可用的 `/main` 一同作为起点；不展开之后到达的版本，不改变方向、类型和上限。集合或确切成员不接受此选项。

边返回方向深度（`upstreamDepth` / `downstreamDepth`）和 `direct`。按 `type`、`evidence` 核对关系，按返回的 `role`、`order` 核对输入角色与顺序。Eagle 的终点边返回 `to: null` 和 `terminal: {target: ...}`，不是已登记的下一个节点。图包成员在未显式查 `member` 边时可解析到确切目标；别名不是另一份原件。

Eagle 的 `version-parent` 表示直接沿革，不代表制作输入。对复用的原件向上追溯 `input/reference/evidence` 时，边保留原登记端点；没有为新版伪造一次调用。反向使用者及已冻结选择仍归原端点。替换原件后不要把旧原件的制作证据归给新文件。

## fetch：取得一个确切文件

`fetch 'ID@VERSION[/MEMBER]' --cache-dir <本地目录>` 只取一个已登记的原件。单一文件版本可省略成员；多文件版本或图包选具体成员，逻辑入口不是可取件文件。Markdown 要求目标源卡与索引指纹匹配、目标有已登记 SHA-256 和唯一工作区位置；不会猜测外部保管路径。Eagle 以主索引中的同库条目绑定定位原件；未命中缓存时使用[本机原件服务的读取会话](eagle-write.md#eagle-写入启用门槛)，不探测库目录、不回退 `file://` 或缩略图。

**缓存命中**：两种适配器都验缓存字节，坏缓存不覆盖。Markdown 用原件 SHA-256 命名缓存；Eagle 还把物理库、逻辑库 ID、条目定位和摘要纳入缓存身份，错库同哈希不复用。Eagle 未命中才开原件流，验会话、完整长度和摘要后发布缓存。登记或导入回执缺原名且需验真时，使用受控原件流的安全 basename，不用展示名代替。

用回执的 `adapter`、`libraryId`、`revision`、`ref`、`path`、`sha256`、`cacheStatus` 和 `hit` 核对目标及副本。命中不证明本次重新读取原件，也不是备份证明。

## 显式维护、恢复与旧归档

- **Markdown 索引**：`maintenance check-index --root <工作区>` 对照源卡和派生索引，只读。经针对该索引的维护授权，执行 `maintenance rebuild-index --root <工作区> --apply`，只是从有效源卡重建派生索引；再运行检查和详情回读。不要手改索引，也不要在普通查询失败时顺便重建。找不到可用程序或索引时，可在获准范围内直接读 Markdown；明确实际读到哪些源卡，不能等同于全索引查询或媒体验真。
- **仅同步 Eagle 条目名称**：固定副本标题已正确、只需修正直接绑定的条目名称时，确认活动库、固定项绑定、读取权限、确切引用和本次原生写授权，执行 `resource-records --adapter eagle --library <库路径> --library-id <库ID> maintenance sync-name 'ID@VERSION[/MEMBER]'`。当前入口读固定副本（不从未发布主 JSON 取标题），经 Eagle 内置 HTTP v2 修名，无须替换 capability；不接受 `--apply`。同一条目有唯一当前版时使用其标题，无当前版且历史标题不一致时拒绝。不读取或比较旧名称、注释和标签，不验真媒体字节；**可能覆盖此前手工修改的名称**，但不会改注释、索引或原件。失败信息区分 `WRITE_NOT_APPLIED`（未发送）、`WRITE_REJECTED`（明确拒绝，不证明回滚）和 `WRITE_OUTCOME_UNKNOWN`（发送后结果不可核实），不是新的 JSON `error.code`。未知先查实际条目，不自动重发；API 成功不代替客户端实看。
- **旧 Markdown 归档**：只有项目明确固定了旧程序的归档才沿用其命令。旧版的顶层 `sync-index` 不适用于 Eagle。

### Eagle 固定项检查

只读检查当前固定条目时，明确同库固定条目 ID 并启动同库原件读取会话。该命令直接取固定项原件和整文件摘要，可用于独立核验发布候选。见[固定项绑定](#eagle-当前索引)及[会话授权](eagle-write.md#eagle-写入启用门槛)。

```text
resource-records --adapter eagle --library <库绝对路径> --library-id <逻辑库ID> --json maintenance initialize-index
```

核对 `result.libraryId`、`result.itemId` 及整文件 `result.revision`。若有 `untitledRecordIds`，按可信来源补查标题。要写本地主索引，需获准执行顶层 `restore`。见[恢复契约](eagle-write.md#从固定副本恢复)。

### Eagle 固定索引迁移

固定项中的业务清单为 schema v1 时，沿用固定项检查的目标和全局参数，改用 `maintenance migrate-index <旧整文件SHA-256>` 做只读预演。核对 `priorRevision`、候选 `revision` 与 `unresolvedParents`。`snapshotBasis: legacy-record` 只说明候选快照取自旧记录。实际迁移须由获准的、已核验支持写入迁移的历史制品完成。旧历史指针的只读诊断仅由启用非生产 feature `eagle-maintenance-trial` 的构建提供。

接手旧启动参数时，按程序同版说明区分旧 `--index-cache-dir` 和现行 `--index-path`。这两个参数互斥；旧缓存路径不能作为现行主索引绑定。

## 机器输出

建议自动化传 `--json`。读取退出码以及 stdout 的 `{version, command, ok, result, diagnostics}` 或失败 envelope 的 `error`。批次停止（`batch-stopped`）看逐项状态与原因；发布或恢复未完成（`replica-incomplete`）看 `result.local`、`result.index`、`result.display`，两种失败仍可能携带 `result`。退出码 0 表示命令成功，1 表示执行失败或停止，2 表示参数错误。协议 `version` 不是程序版本或索引 schemaVersion。stdout 丢失不等于没有写入，按相应操作对账。
