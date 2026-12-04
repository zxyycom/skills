# Eagle 写入、固定副本与恢复（Windows）

资源编辑保存在库外主 JSON。需要把快照交到 Eagle、核实已提交的副本、更新条目展示或从副本恢复时，选择对应操作。

## Eagle 写入启用门槛

| 意图 | 需要的能力和本次授权 |
| --- | --- |
| 查主索引、预览或纯元数据编辑 | 使用库外主 JSON。`batch --apply` 需要本地写入授权。 |
| 登记新媒体 | 授权本地保存和 Eagle 原生导入。需要回读已绑定原件的操作另用原件读取会话。见[登记证据与中断对账](batch-requests.md#恢复与对账)。 |
| 提交有变化的固定副本 | 核准同库固定条目，授权替换并启动读写会话。 |
| 确认副本 | 核准同库固定条目，授权读取原件并记录本机确认。只读会话即可。 |
| 更新受管条目展示 | 原件服务用只读会话即可完成确认。另须取得 Eagle 原生写入授权，覆盖直接绑定媒体的名称、普通标签和备注。 |
| 恢复主 JSON | 核准同库固定条目，授权读取原件与本地恢复写入。只读会话即可。 |

原件读取和替换使用同版「Eagle 本机原件服务」。由操作者在目标库启动所需会话，并在面板核对绑定库与权限。同库会话在关闭面板后继续运行。媒体导入和展示使用 Eagle 的原生接口。

## 显式发布与恢复

各命令共用库、库外主 JSON 与固定条目 ID 绑定。以下命令省略绑定参数，调用时按[目标与固定项绑定](cli-operations.md#eagle-当前索引)传入。

| 要交付的结果 | 命令 | 核对结果 |
| --- | --- | --- |
| 提交当前主索引快照 | `resource-records sync --json` | `result.index.status: submitted` 表示插件已发起一次 SDK 替换并返回受理。保留 `result.libraryId`、`result.itemId` 与 `result.index.candidateSha256` 供独立确认。`unchanged` 表示本地业务清单与已确认快照相同，本次跳过替换。 |
| 只确认固定副本 | `resource-records sync --confirm --json` | 回读同库同 ID 固定项，与未决候选或本机前次已确认快照比较整文件摘要。`result.index.status: confirmed` 与 `targetSha256` 表明本次匹配。新确认写入本机工作态，主 JSON 内容与媒体展示保持原样。 |
| 更新已发布展示 | `resource-records sync --display --json` | 本次先执行相同的副本确认，成功后使用该快照更新直接绑定媒体，读取 `result.display`。可直接运行，无需先单独执行 `sync --confirm`。 |
| 从固定副本恢复 | `resource-records restore --json` | 回读同库副本并按[恢复条件](#从固定副本恢复)安装到主 JSON，分别核对 `result.index` 和 `result.local`。 |

提交时可加 `--expected-target-sha256 <旧固定项整文件SHA-256>`，由插件在实际替换前核对。`--expected-target-sha256`、`--confirm` 和 `--display` 三者互斥，也都不适用于 `restore`。仅需独立验证 `unchanged` 所指的固定副本时，使用 `sync --confirm`。摘要类别见[三类字节摘要](batch-requests.md#三类字节摘要)。

`sync` 在短编辑锁内取得主索引快照，释放编辑锁后检查完整候选并提交。提交结束后仍可继续整理主索引，后续确认针对已提交的候选或此前确认的固定快照。`--confirm` 和 `--display` 至少需要一份未决候选或本机前次确认记录。新机器的可信副本按恢复流程建立本机记录。需要独立查看固定项时使用[固定项检查](cli-operations.md#eagle-固定项检查)，对照其整文件 `result.revision` 与候选摘要。

### 核对未决提交

保留原输出、候选及本机工作回执。Windows 的副本工作态位于当前用户 `%LOCALAPPDATA%`，按库路径和固定条目 ID 隔离。

| 观察 | 下一步 |
| --- | --- |
| 提交回执为 `submitted`，或再次 `sync` 为 `pending` | 在需要核实副本或提交下一版时，等 SDK 结束后运行 `sync --confirm`。未决回执会阻止任何新候选覆盖同一固定项。 |
| 失联、`unknown` 或 `stateError` | 先核对同库同目标，保留现场。`unknown` 仍可能已生效，用 `sync --confirm` 比对整文件摘要。旧摘要、第三个摘要或读取失败都不足以重发。`stateError` 由库维护方核对本机工作态。 |
| `notInvoked` | CLI 未发送或插件明确在 SDK 调用前拒绝。按 `detail` 排除前置问题，再按原授权处理。插件写占用会在这里给出 `BUSY`。 |
| 本机返回 `error.code: busy`，或固定项读回报告 `BUSY` | 前者等占用锁的任务结束。后者等插件面板中的同库同条目替换结束，再执行确认。未决候选继续保留。 |

### 从固定副本恢复

`restore` 从同库同固定 ID 读出完整 v2 快照，验证格式、完整性和可检测的落后或分叉。有未决发布时先按候选摘要核对，匹配后才继续。恢复写入本地主索引及其工作态。

落盘前重验主索引，只初始化缺失文件、保留内容相同的文件，或更新可证仍未修改的已确认基线。保护并发编辑、未发布改动、未结导入回执及可独立证实的编号上界。超限正文保留原文并报告。

恢复完成时，`result.index.status` 为 `read`，查看 `targetSha256` 核对固定项整文件摘要。`result.local.status` 为 `saved` 或 `unchanged`，查看 `revision` 核对主 JSON 原字节。

## 已发布展示

CLI 经 Eagle 内置 HTTP v2（Build 21+）更新已确认快照直接绑定条目的名称、普通标签和备注。未绑定的手工导入由 Eagle 管理。

- 取唯一绑定版或唯一当前版的名称和普通标签。选版有歧义时保留两个字段的已有值，仍可展示已明确绑定的正文。
- 按直接绑定的版本生成 `annotation`。单份绑定用正文原文。多份绑定时，每份以 `----- 可读标题（确切 ref，可标当前） -----` 开头，下一行接原文。唯一当前版居首，其余按确切 ref 排序。无唯一当前时全部按 ref 排序且省略当前标记。同一版只展示一次，保留不同版本间相同的正文和正文中的分隔线。
- 显式 `sync --display` 可覆盖受管条目的手工名称、普通标签与完整备注。保留技术标识。旧备注若是原名、登记身份或幂等事实的唯一来源，可靠交接到可信索引、回执或独立技术标识后才可改写。错库、绑定不明或必需身份无法保全时停止相关写入。
- 从 `result.display.items[]` 核对各 `itemId`。`submitted` 表示原生 API 接受，`unchanged` 表示写前已一致。`nameTags: skippedAmbiguous` 表示存在多个选版候选，名称和普通标签保持原值。`notSubmitted` 为未发送，`rejected` 为 API 拒绝，`unknown` 为结果未知。整批 `incomplete` 时仍以逐条结果区分已提交和未完成，重试前核对未知条目。需要验收最终名称、标签或完整备注时，用条目 ID 独立读取 Eagle 字段，按需在客户端实看。单版正文限额见[正文规则](batch-requests.md#eagle-版本正文)。只需修名称时使用[独立维护入口](cli-operations.md#显式维护恢复与旧归档)。
