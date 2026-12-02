# Resource Records 命令契约

本文负责目标绑定、查询、验真与索引维护。查阅 [`show`](#show列表筛选搜索详情)、[`trace`](#trace按方向追溯同一修订) 和 [`fetch`](#fetch取得一个确切文件)；写库请求由 [YAML batch](batch-requests.md) 定义，可复制的流程见[隔离示例](examples.md)。`resource-records` 指 [skill 入口](../SKILL.md)所述的同版程序；`--help` 列出日常与维护参数。程序、接口或适配器缺失时报告缺口，不自动安装、回退或改走其他库。

## 绑定目标和授权

| 适配器 | 目标参数 | 权威记录及前置 |
| --- | --- | --- |
| Markdown（默认，也可显式指定 `--adapter markdown`） | `--root <工作区>`，默认当前目录；`--resources-dir <相对路径>`，默认 `resources`。 | 从该目录读取 `resource-index.json`，按需回读 `records/` 中的源卡。列表及关系是索引投影，不自动扫描索引未收录的卡。 |
| Eagle | `--adapter eagle --library <库目录> --library-id <库ID>`；可加 `--index-cache-dir <库外本地目录>`。 | Eagle V4 必须已打开指定库，官方 MCP Server 插件的本机服务须可用。程序核对活跃物理路径与库记录的 ID；路径、ID 缺一不可。仅 YAML 静态预检不需要打开库。 |

Markdown 的 `--library` 也能绑定工作区目录，但不要与 `--root` 同传；示例统一用 `--root`。Markdown 的自定库 ID 是调用方为该路径声明的标识，不是源卡对库身份的独立担保。

查询不修改库。Eagle 的本机索引缓存和 `fetch` 文件缓存用各自独立、互不重叠的目录，置于 Eagle `.library` 之外；`fetch` 的目录也不得与 Markdown 资源目录重叠。库写入须授权到目标、动作、对象和恢复范围；同一库只用一个写入方。隔离试跑另用独立库和缓存。

### Eagle 当前索引

Eagle 的 `show`、`trace`、`fetch` 和绑定库的 `batch --preview` / `--apply` 除库路径与库 ID 外，还须在 CLI 进程环境设置 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID`，值为库维护方确认的 **Eagle 固定索引条目 ID**，不是库 ID 或索引修订号。未绑定时拒绝，不会发现或回退到历史指针。

固定 ID 路径读取整份当前索引，校验库身份、索引身份和完整性后才更新库外本机副本；本次查询使用同一份已校验内容。索引缺失、身份有歧义或有限重试后仍无法刷新时明确报错，保留原来的好缓存，不以旧缓存冒充本次结果。刷新对库只读，不创建或修复索引，不扫描旧候选索引。

日常加载要求索引内每条资源及集合都有[有效的正式 `title`](batch-requests.md#eagle-资源标题)。缺失或无效时报 `MIGRATION_REQUIRED` 并指出记录 ID，保留本机好副本；不以 ID、文件名或 Eagle 显示名补标题。索引准备和历史诊断交[库维护方](#显式维护恢复与旧归档)。

日用加载只接受索引 schema v2：查询和需要绑定库的业务操作都不读取 v1 或隐式升版；遇到 v1 交给[显式迁移](#eagle-固定索引迁移)。这不影响 v2 索引中的确切资源版本（如 `ID@v1`）。YAML 静态预检不绑定库，因此不能证明索引已经升版。v2 中的 `snapshotBasis: legacy-record` 表示资料来自可核实的旧记录，不证明历史版本当时的值；当前版不明时不猜测。[v2 业务清单 schema](eagle-version-index.schema.json)描述现行发布形状，不是历史 v2 能否读取的判据。

批次应用前，由库维护方完成[隔离验收和 Windows 插件绑定](eagle-write.md)。涉及 Eagle 条目展示时，CLI 还需 Eagle 内置 HTTP v2（Build 21+）；资料变更的展示与固定索引分别核对。仅修名称的维护操作及其不同的回执边界见[显式维护](#显式维护恢复与旧归档)。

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

查询 v2 的确切版本或成员时，`result.selected` 给出 `ref`、该版自有 `snapshot`、`parent`、`current`（未知时为 null）；单个原件或冻结别名还可回读其摘要。以所查版快照而非裸 ID 的摘要标题为准。共享媒体条目不合并不同版本；要验证客户端展示，另核对条目名称、受管注释中 `versions[]` 的确切引用、快照和当前标记。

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

`fetch 'ID@VERSION[/MEMBER]' --cache-dir <本地目录>` 只取一个原件。单一文件版本可省略成员；多文件版本或图包选具体成员，逻辑入口不是可取件文件。Markdown 要求目标源卡与索引指纹匹配、目标有已登记 SHA-256 和唯一工作区位置；不会猜测外部保管路径。Eagle 从绑定库的记录定位对象，缓存未命中时通过 Eagle 提供的原件读取，不拿缩略图代替。

用库外目录；CLI 验证缓存已有内容，坏缓存不覆盖。新副本验证后才发布。回执中的 `adapter`、`libraryId`、`revision`、`ref`、`path`、`sha256`、`cacheStatus` 和 `hit` 用于核对目标及副本；不要根据文件名猜下载成功。缓存命中证明这份副本的指纹匹配，不证明本次从源重新取件或原件有备份。错库、目标不明确、原件不可验真或缓存损坏时停止交付，报告具体失败；不要覆盖受损副本或改用不确定的文件。

## 显式维护、恢复与旧归档

- **Markdown 索引**： `maintenance check-index --root <工作区>` 对照源卡和派生索引，只读。经针对该索引的维护授权，执行 `maintenance rebuild-index --root <工作区> --apply`，只是从有效源卡重建派生索引；再运行检查和详情回读。不要手改索引，也不要在普通查询失败时顺便重建。找不到可用程序或索引时，可在获准范围内直接读 Markdown；明确实际读到哪些源卡，不能等同于全索引查询或媒体验真。
- **Eagle 固定项诊断**：库维护方用已核对的活动库、逻辑库 ID 和固定条目 ID 运行 `maintenance initialize-index`（不加 `--apply`）。这是只读检查，不刷新日用缓存；回执的 `untitledRecordIds` 指出缺少有效标题的记录。旧指针和快照的只读诊断只在显式启用非生产 Cargo feature `eagle-maintenance-trial` 的构建中提供，不是日用回退，也不发布旧指针。
- **仅同步 Eagle 条目名称**：索引标题已正确、需要修正直接绑定的 Eagle 条目名称时，确认活动库、固定索引绑定、确切引用和本次写授权，执行 `resource-records --adapter eagle --library <库路径> --library-id <库ID> maintenance sync-name 'ID@VERSION[/MEMBER]'`。需要 Eagle 内置 HTTP v2，不需要固定索引替换插件；不接受 `--apply`。只定位直接绑定的条目；同一条目有唯一当前版时使用其标题，无当前版且历史标题不一致时拒绝。操作不读取或比较旧名称、条目注释和标签，也不以展示计划或回执作为写前条件；**可能覆盖此前手工修改的条目名称**。一次提交 `id` 和 `name`，不修改条目注释、索引或原件，也不重新验真原件；成功不证明待处理的条目注释或展示回执已恢复。失败信息区分 `WRITE_NOT_APPLIED`（请求构造或连接失败、尚未发送）、`WRITE_REJECTED`（服务明确拒绝，不据此推断回滚）和 `WRITE_OUTCOME_UNKNOWN`（发送后失联或结果不可核实）；这些标记位于错误信息，不是新的 JSON `error.code`。结果未知时名称可能已变更，先核对实际条目，不自动重发；API 成功也不代替客户端实看。真实资料变更仍使用登记或订正流程。
- **旧 Markdown 归档**：只有项目明确固定了旧程序的归档才沿用其命令。旧版的顶层 `sync-index` 不适用于 Eagle。

### Eagle 固定索引迁移

仅由库维护方处理已绑定的固定 schema v1 条目，不用于寻找旧指针或新建固定项。全程核对同一活动库、逻辑库 ID 和 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID`；从基线检查到回读保持单一写方。

1. 用 `resource-records --adapter eagle --library <库路径> --library-id <库ID> --json maintenance initialize-index` 确认 `result.libraryId`、`itemId` 和 `revision`。固定项的 `revision` 是**原始整文件** SHA-256，不是信封内 payload 的摘要。若有标题缺口，先交维护方用可信来源处理，不猜标题。
2. 按同一条目 ID 从获准的 Eagle 原件读取路径取得完整索引字节，备份到库外并重算 SHA-256，必须与上一步 `revision` 一致。维护命令不导出备份；未能验真备份，或未确认适用的恢复路径，不提交替换。备份不等于可用回滚：本发布路径拒绝 v2 降为 v1。
3. 沿用同一命令前缀，运行 `maintenance migrate-index <旧整文件SHA-256>`，不加 `--apply`。确认 `status: ready`、库 ID、条目 ID、`priorRevision` 和拟发布的 `revision`。预演不替换索引。`unresolvedParents` 按原边列出 ID 和确切端点：该版的唯一 `parent` 未填写，原边仍保存在 `relations`，可按 `version-parent` 追溯。迁移不从单版、跨 ID 前序或用途选用推断当前版；未知的 `current` 回读为 null。旧摘要漂移或转换失败时停止，不换摘要直接重试。
4. [正式 Windows 写入插件](eagle-write.md#绑定-windows-后台伴随插件)已绑定且取得针对这次替换的授权后，以同一旧摘要运行 `maintenance migrate-index <旧整文件SHA-256> --apply`。预期 `status: migrated`；迁移只发布索引，不登记资源或同步媒体展示。
5. 新进程按同一固定 ID 回读：用 `maintenance initialize-index` 核对诊断中的库 ID、条目 ID 和整文件摘要与预演一致，再用只接受 v2 的日用 `show` 回读代表性确切版本；需要核对历史边时另查 `trace`。结果未知时停止提交，独立回读当前摘要并与旧摘要、预演摘要比对；不可读、仍为旧摘要或读到第三个摘要时，交维护方核对活动库和插件回执，不据此自动重发。

## 机器输出

建议自动化传 `--json`。读取退出码以及 stdout 的 `{version, command, ok, result, diagnostics}` 或失败 envelope 的 `error`；批次停止还必须读取逐项状态与原因。批次停止时 `ok: false`、`error.code: batch-stopped`，仍可同时有 `result`。退出码 0 表示命令成功，1 表示执行失败或停止，2 表示参数错误。帮助及程序版本是文本；协议 `version` 不是程序版本或 Markdown schemaVersion。stdout 丢失不等于没有写入，按操作的回读证据核对。
