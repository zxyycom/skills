# YAML 请求：登记和编辑

资源内容的写入使用 `batch`，包括单项写入。先按[命令契约](cli-operations.md#绑定目标和授权)确认库和授权，回读确切版本、当前字段和关系 ID，再编写请求；不要用猜测的旧值或隐含的“最新版”替代。

## 静态预检与应用

```sh
resource-records batch --request-file edit.yaml --json
```

Eagle 请求的预检显式加 `--adapter eagle`；`body_file` 和 `expected_index_sha256` 属于 Eagle 请求语法。无须为了静态预检指定库路径或打开库。

请求文件使用 UTF-8，最多 1 MiB（1,048,576 字节）。此上限只针对 YAML，不限制所引用原件的大小。

原生 CLI 无绑定时只读请求及引用的本地文件。通过时返回 `static-passed`、请求中的库 ID、从 1 起的操作编号及适用的原件路径和 SHA-256；每项的 `unchecked` 列出未核实的前提。传入 Eagle 主索引绑定时会另读主 JSON，检查库身份并报告已存正文超限；仍不连接 Eagle。静态通过不证明基版存在或编号已分配。应用须显式绑定同一库 ID；可选[单项主索引预览](#预览单项主索引变更)。

| 适配器 | 应用范围 |
| --- | --- |
| Markdown | 只对已有资源卡做 `metadata-update`，且 `expected`、`set` 均只含 `tags`。可无损更新时保留无关字段、正文与用途选择，并更新派生索引。现有索引及源卡必须通过前置核对；其他操作或字段（包括 `title`）整批在首项写入前拒绝，不自动转换成手编卡。 |
| Eagle | 在[同库主索引](cli-operations.md#eagle-当前索引)提交登记、元数据、关系和冻结图包。纯元数据可离线保存；新 `source` 的导入和已绑定原件的验真各有前置，见[原件导入](#eagle-原件导入)。 |

Eagle 批次在短锁内读最新 JSON、按序计划并原子提交本地变更。`auto` 只在锁内递增 `idHighWater`，预检不占号；可信独立证据表明已见到更大的编号时拒绝倒退，没有证据不保证发现。媒体 I/O 不持编辑锁；回到提交前重获锁，按最新状态重验。锁只在被占用时每 500 ms 重试，最多 6 次；首次获取失败不会提交或触发 Eagle 副作用，媒体完成后获取失败仍须保留回执。

`batch --apply` 完成后核对逐项保存和媒体回执。需要发布固定副本或更新展示时，再按[副本契约](eagle-write.md#显式发布与恢复)选择获准的命令。

## Eagle 版本登记与订正

从下表选择意图。可复制的单项请求见[隔离示例](eagle-examples.md#eagle-隔离版本登记)；[版本请求 schema](eagle-version-request.schema.json)覆盖单项订正，以及把 `request_id` 放在**操作项**的自动领号和后继登记。它不是全部合法请求的校验器：CLI 也支持下述根级登记键和多项批次。其他动作见[通用请求字段](#请求字段)。

| 意图 | 字段与结果 |
| --- | --- |
| 首次登记，系统领号 | `action: register`，操作项填 `target_id: auto`、`source` 和 `title`，另按下文提供 `request_id`。可带操作级元数据及 `expected_sha256`。不带 `ref`；本地保存后得到新 ID 的当前 `v1`。已知首次登记引用仍可用显式 `ref`。 |
| 旧资料当时成立，现在要发新版 | `action: register`，必填 `successor_of`（同库确切**整版**）及库内稳定的 `request_id`。不要填结果 `ref`。省略 `target_id` 保留 ID；`auto` 领库内下一号；核准映射可给未占用的正十进制**字符串**，如 `"73"`，不带前导零。沿革内续发 `vN`，换号也不从 v1 重计。 |
| 旧值录错，只改那一版 | `action: metadata-update`，给整版 `ref`、`expected` 与 `set`，不领号、不发后继。见[独立订正示例](../examples/eagle-edit-version.yaml)与[请求字段](#请求字段)。若已发布索引标题正确、仅条目名字错，走[名称同步维护](cli-operations.md#显式维护恢复与旧归档)。 |

后继从基版复制 `title/tags/collections/uses/body`，再以可选 `set` 整字段替换；列表不合并，`[]` 清空，备注可用空串，未知键和 `null` 拒绝。`uses` 是检索字段，不是项目选用。默认不切换当前版；`make_current: true` 切换同一沿革的当前版，旧引用、项目已选版本和文件名不改。

**后继的两项独立选择**（每格是一种请求，不是四个步骤）：

| 新版用哪个 ID？ | 复用全部原件 | 替换一个原件 |
| --- | --- | --- |
| 保留基版 ID | 两个字段都省略。例如只改标题，无需交文件。 | 不填 `target_id`，给 `source`。例如同号换图。 |
| 换新 ID | 给 `target_id`，不填 `source`。换号不必重新导入。 | 同时给 `target_id` 和 `source`。旧版仍绑定旧原件。 |

换原件是为后继导入新媒体，不调用插件去覆写旧条目的字节。可用 `expected_sha256` 钉住输入字节；基版有多个自有原件时，还须用 `replace_member` 点名其中一个（主文件为 `main`），其他成员和顺序不变。这两个字段只随 `source` 使用。冻结图包可继承原有别名、顺序、确切目标和摘要；要重编用 `pack-create`，不能用 `source` 改绑冻结成员。

含自动领号或后继登记的多项批次必须在 YAML 根提供稳定的 `request_id`，各项均须是这两种 `register`，不再填写操作级 `request_id`；单项可用操作级键，或用根键并省略操作级键，不能两层同填。每一行是独立动作，即使内容相同也不合并。批次键用于[验真后的续做](#恢复与对账)，不能对更改后的登记内容或原件字节复用；结果引用以执行回执 `evidence.result.ref` 为准。

例如，同一获准批次分别为两个原件领号：

```yaml
library_id: demo-eagle
request_id: demo-two-items
path_root: originals
operations:
  - action: register
    target_id: auto
    title: 第一张
    source: first.png
  - action: register
    target_id: auto
    title: 第二张
    source: second.png
```

这只是请求形状；须先准备获准原件和目标库。原生 CLI 可不绑定库做静态预检；多项不支持 `--preview`。实际编号及每项状态须在绑定应用的结果中核对。

### Eagle 原件导入

含 `source` 的首次登记或换件后继，须授权写入库外主 JSON 和向目标 Eagle 库导入新条目。让目标库处于活动状态，启动 Eagle 官方 MCP Server 的本机接口；Resource Records 的 `batch --apply` 直接调用该接口的 `item_add`，用返回的条目 ID 登记。由 `batch` 持有登记键、写入回执和提交登记，手工导入或另行调用 `item_add` 不能代替该步骤。

正常导入不回读新原件，也不要求启动本机原件服务。需要重新验真已有绑定时（如复用已登记原件、引用既有原件的图包、未结导入对账），另需同库[原件读取会话](eagle-write.md#eagle-写入启用门槛)，只读权限即可。同批随后引用本批新导入的原件时，沿用导入回执的条目 ID 和已核对的输入摘要。确切的导入证据和中断步骤见[恢复与对账](#恢复与对账)。

### 预览单项主索引变更

1. 先运行无 `--preview`、无 `--apply` 的静态预检。它不会分配引用、查看 Eagle 条目或返回计划摘要。
2. 带上[主索引绑定](cli-operations.md#eagle-当前索引)运行 `batch --request-file <请求> --preview --json`。它离线预演一个操作，不占号、不读取 Eagle 现有名称或注释，不证明原件已导入。确认 `result.status: previewed` 和 `result.libraryId`，在 `summary` 核对引用、前序、字段、成员及当前版变化；保留请求与 `result.planDigest`，检查 `bodyViolations` 和 `candidateBodyViolations`。
3. 取得对应写入授权后，以相同绑定、请求和原件执行 `batch --request-file <请求> --apply --json`。要求与已审单项计划一致时，加 `--expect-plan <原 planDigest>`；该参数只供单项应用，`--preview` 与 `--apply` 互斥。计划变化则重新预览及确认，不直接换新摘要重试。计划摘要不是下面三类字节守卫。
4. 看退出码及 `result.operations[]` 的 `evidence.result` 和 `evidence.localCommitted`。用 `show` 查确切快照、`trace` 查前序。有媒体导入时按[恢复与对账](#恢复与对账)核对回执和确切原件。

### Eagle 资源标题

`title` 是资料标题，不是原件的 `filename`；改名不改文件名或字节。显式 `ref` 的 `register` 或 `pack-create` **首次建立资源 ID** 时必填正式标题；向已有资源追加时可省略以沿用现值，若填写则必须匹配。后继要变更标题则在 `set.title` 填新版标题。标题不得为空、全为 Unicode 空白或包含 NUL；不会修剪后再存。

上述显式 `ref` 写法省略标题可过静态预检；应用时如果该资源 ID 尚不存在，以 `TITLE_REQUIRED` 在本地提交与 Eagle 副作用前拒绝。首次自动领号则在预检时就要求标题。已登记标题录错用确切版本订正，旧标题当时成立则发后继；旧索引缺标题走[显式维护](cli-operations.md#显式维护恢复与旧归档)。

### Eagle 版本正文

`body` 是某个确切版本自己的 Markdown 文本，不是 Eagle 的 `annotation`。首次登记在操作项写 `body` 或 `body_file`；后继和订正在 `set` 写，被订正的旧值用 `expected.body` **文本**匹配。`body` 和 `body_file` 互斥；`body_file` 读取 `path_root` 下的 UTF-8 `.md` 普通文件（缺省根为请求文件所在目录），拒绝越界、链接及非普通文件。按实际文本判断幂等，原样保留相对链接，不读取附件、不监视外部正文。省略保留既有语义；要清空用 `body: ""`。

每个确切版本最多 **1000 Unicode 码点**，历史版和当前版同限，Markdown 符号、空白和换行都计数，不按字节或 UTF-16 单元计。应用按预计最终状态检查所有受影响确切版本（含正文未改的），任何超限在首轮即拒绝整批并报告 `ref`、实际长度和上限；媒体 I/O 后按最新状态重检，若此时不符，本地不提交但仍保留媒体副作用和回执。

超限历史正文可离线查原文并逐项订正，其他卡仍可编辑。绑定的离线预检与合法恢复保全并报告超限。`sync` 提交和 `sync --display` 更新展示均以对应快照的全部版本通过限额检查为前提。组合 `annotation` 的容量另行验收。[已发布展示](eagle-write.md#已发布展示)

### 三类字节摘要

三者均为无前缀的 64 位小写十六进制 SHA-256，不可互换。

| 参数 | 核验的对象和时机 |
| --- | --- |
| YAML 根 `expected_index_sha256` | 之前审阅的 Eagle `show --json` 的 `result.revision`，即库外主 JSON **原字节**。编辑锁内比较；首次失配无本地提交或 Eagle 副作用，媒体后失配只拒绝本地提交并保留副作用／回执。不转发给插件。 |
| 操作项 `expected_sha256` | 有 `source` 的登记输入**原件字节**，不是基版或固定条目。见[锁定登记字节](#锁定登记字节)。 |
| `sync --expected-target-sha256` | 事先验真的目标 Eagle 固定条目**旧原件整文件**；仅当替换时用于插件守卫 `expectedSha256`。见[显式发布与恢复](eagle-write.md#显式发布与恢复)。 |

### 锁定登记字节

要将获准的原件字节绑定到请求，在有 `source` 的登记项填写同层的 `expected_sha256`：无 `sha256:` 前缀的 64 位小写十六进制。可先做一次预检取得实际摘要，经核对后写回 YAML，再运行预检及获准的应用。两阶段均与实际读取的字节比较；任一登记项摘要不匹配，整批在暂存原件和首项写库前拒绝。应用使用执行时验真的私有副本，保留原文件名。

省略该字段仍会计算摘要，但静态预检不是审批快照：应用读取的可能是后来替换的原件。字段钉的是字节，不替代目标库、元数据、版本或写入授权核对。

## 请求字段

请求为单份 UTF-8 YAML 文档，根对象包含 `library_id`、非空的 `operations` 列表，可选 `path_root`；Eagle 另可用根级 [`request_id`](#eagle-版本登记与订正) 与 [`expected_index_sha256`](#三类字节摘要)。默认以请求文件所在目录为原件根；`path_root` 相对此目录，`source` 相对原件根。使用获准的普通本地原件，来源必须位于原件根内、不经过链接；应用时原件须在目标库外。未知键、重复键、显式 `null`、YAML 别名及标签均拒绝。版本或成员引用使用同版查询返回的确切引用，不在查询与 YAML 之间转换语法；需要原件的字段必须能定位到唯一原件。ID、版本和成员键以 ASCII 字母或数字开头，其余可含 ASCII 字母、数字及 `._-`。同批先定义，再引用；禁止前向引用和重复定义。

| `action` | 字段及语义 |
| --- | --- |
| `register` | 除上述自动领号与后继登记外，可用显式 `ref`（确切原件身份）、`source`（本地原件相对路径）；另可填 `expected_sha256`、`title`（见[标题规则](#eagle-资源标题)）、`tags`、`collections`、`uses`、[`body` 或 `body_file`](#eagle-版本正文)，均与 `ref`、`source` 同层。原件变化应另用版本。 |
| `metadata-update` | Eagle 订正已有版本的资源必须使用整版 `ref`，单版和多版均不接受裸 `id`；无版本目录或集合可用 `id` 编辑自身。Markdown 使用 `id`。另填 `expected`（旧值）、`set`（新值）。两者显式填写同一组非空语义字段，可选 `title`、`tags`、`collections`、`uses`、`body`；Eagle 的 `set.body_file` 对应 `expected.body`。`title` 新旧均非空；列表无重复，替换整个字段。明确清空列表或正文用空列表或空字符串，不用 `null`。 |
| `relation-add` | `id`（关系 ID）、`from`、`to`、`type`，可选 `role`、`order`、`terminal`、`evidence`。一般端点须是确切引用；带 `terminal: true` 时，`to` 是终点描述而非进一步可展开的引用，仅静态接受于 `input`、`reference`、`evidence`。实际输入必须给 `role` 和正整数 `order`；其他类型不填 `order`。证据填可回查的实际记录定位，不从图像相似推定输入。 |
| `relation-update` | `id`、至少一个 `to` 或 `role`；这不是重命名、改类型、改顺序或覆盖整条关系的接口。 |
| `relation-remove` | `id`。解除关系，不删除原件；先回读确认关系身份和影响。 |
| `pack-create` | `ref` 为图包版本；`title` 与 `ref` 同层（见[标题规则](#eagle-资源标题)）；`members` 为按用途排列的非空列表，每项 `{id, target}`。别名唯一且不是 `main`，目标是确切的已登记原件，不能指向别名。此入口创建仅含别名的图包；同版只有别名、顺序、确切目标和摘要完全一致时才接受重复声明，变更须创建新版本。 |

`relation-add` 静态认可的类型为 `input`、`reference`、`version-parent`、`preview-of`、`member`、`selection`、`evidence`、`collection`、`parent`；这不是适配器的写能力清单。图包用 `pack-create`；关系编辑不能改绑[冻结别名的锁定端点](cli-operations.md#eagle-图包成员与选用)。项目确认用途按[用途选择](organization.md#关系与当前选择)记录。

## 恢复与对账

从 `result.operations[]` 回读逐项状态、原因和 `evidence`。本地提交与媒体导入可各自完成，尤其要保留本地未提交时留下的媒体回执。

| 回执字段 | 本次可以据此判断 |
| --- | --- |
| `localCommitted: true` | 本地业务变更已保存，或匹配同一已保存的结果。实际引用见 `evidence.result.ref`。 |
| `importStatus: confirmed` | `itemId` 已取得，即使随后保存本机回执失败也可能返回该 ID。是否已保存主索引另看 `localCommitted`。正常导入或复用已提交的登记回执时，`originalVerified: false`，本次未回读原件；复用已提交回执另见 `replayed: true`。 |
| `originalVerified: true` | 本次对账已读取 Eagle 原件且核对完整摘要。其他验收场景可用已提交引用执行 `fetch`，要证明本次从 Eagle 读取时用独立空缓存目录。[取件与缓存](cli-operations.md#fetch取得一个确切文件) |
| 失败项为 `status: not-applied`、无 `importStatus`，且 `reason` 表明该项 Add 未发送（如 `IMPORT_NOT_SENT`） | 可以纠正前置问题后以同一登记意图继续。单看 `not-applied`、缺少 `importStatus` 或同批另一项的 `reason`，都不能作此判断。 |
| `importStatus: unknown` | 导入可能已发生，或虽确定 Add 未发送，但恢复可重试回执未能落盘。以 `reason` 区分；两种情况都保留未决状态，先按登记键对账。 |

正常登记在导入前持久化同库登记键，并为导入条目写 `rr-registration-*` 技术标识供中断后检索。

1. 中断或结果未知时，保留原请求、`request_id`（如有）、文件名与字节、计划及回执。若同键仍在执行，等原操作结束。副本发布或展示结果按各自回执对账。[固定副本对账](eagle-write.md#核对未决提交)
2. 确定未发送且未决状态已解除时，纠正原因后可用原请求、同一登记键继续；同批其他项仍按各自回执判断，勿把某一项未发送当成整批没有副作用。
3. 用原登记意图继续未结导入时，须核对同库、同登记键、唯一条目 ID、原名和完整摘要，并通过当前索引的冲突检查。原名以可信索引或回执为准，缺少持久证据时按受控原件流规则核对。没有命中、多命中或证据不足时，保留回执，交由库维护方核对；不要另换登记键绕过未决状态。同键意图、原名或字节变化会报冲突。若有并发编辑造成的预览或摘要守卫变化，重新审阅并获准后再继续同一登记意图。[取件与原名](cli-operations.md#fetch取得一个确切文件)
4. 纯元数据操作中断后回读 `show` 的确切版与当前字段，按需重新预览，再提交仍需处理且获准的字段。
