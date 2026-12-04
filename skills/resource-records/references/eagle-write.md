# Eagle 写入、固定副本与恢复（Windows）

本页负责把库外主 JSON 的快照提交到 Eagle 固定条目、确认该副本、按已确认快照更新条目展示，以及从副本恢复主 JSON。资源登记、原件导入及本地编辑从 [YAML 请求](batch-requests.md)进入。

## Eagle 写入启用门槛

读取原件或替换固定项时，使用与 CLI 同版的 Windows「Eagle 本机原件服务」。由操作者在目标活动库选择所需权限、点「启动当前库」，在面板核对会话绑定库和权限；读写还须核对库路径并点「授权并启动」。同库会话在关闭面板后继续运行。

只读会话限定的是本机原件服务权限。更新条目展示另走 Eagle 内置 HTTP v2，需要独立的原生写入授权。常规新媒体导入所需的是 [Eagle 官方 MCP Server 的本机接口](batch-requests.md#eagle-原件导入)。

## 显式发布与恢复

先按[目标与固定项绑定](cli-operations.md#eagle-当前索引)核准同库固定条目，并把其 ID 设为调用进程的 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID`。下表只变化命令部分；例如，提交快照的完整命令形状为：

```text
resource-records --adapter eagle --library <库绝对路径> --library-id <逻辑库ID> --index-path <库外主JSON绝对路径> --json sync
```

| 要交付的结果 | 命令 | 前置与核对结果 |
| --- | --- | --- |
| 提交当前主索引快照 | `sync` | 替换须有授权的读写会话。`result.index.status: submitted` 表示插件已发起一次 SDK 替换并返回受理；保留 `result.libraryId`、`result.itemId` 和 `result.index.candidateSha256`。`unchanged` 表示本地业务清单与上次确认的快照相同，本次跳过替换，也未重新回读固定项。 |
| 只确认固定副本 | `sync --confirm` | 授权读取固定项并记录本机确认，本机原件服务只读即可。`result.index.status: confirmed` 和 `result.index.targetSha256` 表明整文件摘要匹配。主 JSON 内容和条目展示保持原样。 |
| 更新已发布展示 | `sync --display` | 本次先执行相同的副本确认，成功后再经获准的 Eagle 内置 HTTP v2 写入[条目展示](#已发布展示)。可直接运行，无需先执行 `sync --confirm`。分别核对 `result.index` 和 `result.display`。 |
| 从固定副本恢复 | `restore` | 本机原件服务只读即可，另须授权[恢复主 JSON](#从固定副本恢复)。分别核对 `result.index` 和 `result.local`。 |

提交时可加 `--expected-target-sha256 <旧固定项整文件SHA-256>`，由插件在进入 SDK 前核对；该守卫无法防止核验后的外部并发修改。`--expected-target-sha256`、`--confirm` 和 `--display` 三者互斥，也都不适用于 `restore`。摘要类别见[三类字节摘要](batch-requests.md#三类字节摘要)。

`sync` 在短编辑锁内取得主索引快照，释放编辑锁后检查完整候选并提交。未决候选不阻止继续在本地编辑。`--confirm` 和 `--display` 优先核对未决候选；没有未决候选时核对本机前次确认记录。二者都不取当前主 JSON 作为确认或展示依据。新机器没有工作记录时，按恢复流程从可信副本建立本机记录；仅独立查看固定项时用[固定项检查](cli-operations.md#eagle-固定项检查)，对照整文件 `result.revision`，该检查不结清本机未决提交。

### 核对未决提交

分开判读 `result.local`、`result.index` 和 `result.display`。只要出现 `result.stateError`，即使已有 `submitted` 或 `confirmed`，也须保留原输出、候选及本机工作回执，由库维护方核对。Windows 副本工作态位于当前用户 `%LOCALAPPDATA%`，按库路径和固定条目 ID 隔离；清理工作态或改绑固定项都不能替代对账。

| 观察 | 下一步 |
| --- | --- |
| 提交回执为 `submitted`，或再次 `sync` 为 `pending` | 需要核实副本时，用 `sync --confirm` 或按需用 `sync --display`。要提交下一版，先确认并结清未决候选，再另行提交；未决期间 `sync` 不发送新替换。 |
| 失联或 `unknown` | 写入仍可能已生效。保持同一绑定，用 `sync --confirm` 对账。摘要匹配只证明本次回读内容；仍是旧摘要、第三个摘要或读取失败时，保留未决状态并交库维护方核对，不重发。 |
| `notInvoked` | CLI 未发送或插件明确在 SDK 调用前拒绝。按 `detail` 排除前置问题，再按原授权处理。插件写占用会在这里给出 `BUSY`。 |
| 本机返回 `error.code: busy`，或固定项读回报告 `BUSY` | 前者等占用锁的任务结束。后者到面板「正在等待 Eagle 返回」核对库和条目，等在途替换结束后再确认。停止会话不能撤回已进入 SDK 的调用。 |
| `notAttempted` 或没有阶段回执 | 先读 `error` 及适用的 `result.bodyViolations`。全量正文不合规会阻止提交或展示写入；如果提交后失去回执，仍按失联对账。 |

### 从固定副本恢复

`restore` 从同库同固定 ID 读出完整 v2 快照，验证格式、完整性和可检测的落后或分叉。有未决发布时先按候选摘要核对，匹配后才继续。恢复写入本地主索引及其工作态。

落盘前重验主索引，只初始化缺失文件、保留同一业务清单的本地文件，或更新可证仍未修改的已确认基线。保护并发编辑、未发布改动、未结导入回执及可独立证实的编号上界。超限正文保留原文并报告。

恢复完成时，`result.index.status` 为 `read`，查看 `targetSha256` 核对固定项整文件摘要。`result.local.status` 为 `saved` 或 `unchanged`，查看 `revision` 核对主 JSON 原字节。

## 已发布展示

CLI 经 Eagle 内置 HTTP v2（Build 21+）更新已确认快照直接绑定条目的名称、普通标签和备注。只有版本的主文件和自有成员直接绑定；冻结图包中的别名不另行贡献展示。

- 取唯一绑定版或唯一当前版的名称和普通标签。选版有歧义时保留两个字段的已有值，仍可展示已明确绑定的正文。
- 按直接绑定的版本生成 `annotation`。单份绑定用正文原文。多份绑定时，每份以 `----- 可读标题（确切 ref，可标当前） -----` 开头，下一行接原文。唯一当前版居首，其余按确切 ref 排序。无唯一当前时全部按 ref 排序且省略当前标记。同一版只展示一次，保留不同版本间相同的正文和正文中的分隔线。
- 显式 `sync --display` 可覆盖受管条目的手工名称、普通标签与完整备注。保留技术标识。旧备注若是原名、登记身份或幂等事实的唯一来源，可靠交接到可信索引、回执或独立技术标识后才可改写。错库、绑定不明或必需身份无法保全时停止相关写入。
- 从 `result.display.items[]` 按 `itemId` 核对。`submitted` 表示原生 API 接受，`unchanged` 表示写前已一致。`nameTags: skippedAmbiguous` 表示无唯一选版，名称和普通标签保持原值。`notSubmitted` 为未发送，`rejected` 为 API 拒绝，`unknown` 为结果未知。`result.display.status: incomplete` 时以逐条结果区分已提交和未完成；`failed` 则看整批的 `detail`。展示未完成不推翻已经确认的副本。
- 重试前独立核对结果未知的条目。需要验收最终名称、标签或完整备注时，按 [Eagle 原生条目入口](cli-operations.md#eagle-原生条目与未登记资源)凭条目 ID 回读字段，按需在客户端实看。组合备注的实际容量按该回读核验；[单版正文限额](batch-requests.md#eagle-版本正文)不等于组合备注的宿主容量。只需修名称时使用[独立维护入口](cli-operations.md#显式维护恢复与旧归档)。
