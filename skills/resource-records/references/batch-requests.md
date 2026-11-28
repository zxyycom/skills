# YAML 请求：登记和编辑

资源内容的写入使用 `batch`，包括单项写入。先按[命令契约](cli-operations.md#绑定目标和授权)确认库和授权，回读确切版本、当前字段和关系 ID，再编写请求；不要用猜测的旧值或隐含的“最新版”替代。

## 静态预检与应用

```sh
resource-records batch --request-file edit.yaml --json
resource-records batch --request-file edit.yaml --adapter eagle --library "<库目录>" --library-id "<库ID>" --apply --recovery-dir "<已有库外恢复目录>" --json
```

第一条只读请求与登记原件。通过时返回 `static-passed`、库 ID、按序的一基操作编号及适用的原件路径和 SHA-256；`unchecked` 列出未查的库身份、能力、库内现状、冲突和授权。第二条须获准写入后才执行。应用须显式绑定目标，使 `--library-id` 与请求一致，并固定使用已存在、与目标互不包含的本地恢复目录。Markdown 用 `--adapter markdown --root "<工作区>"`。

| 适配器 | 应用范围 |
| --- | --- |
| Markdown | 只对已有资源卡做 `metadata-update`，且 `expected`、`set` 均只含 `tags`。可无损更新时保留无关字段、正文与用途选择，并更新派生索引。现有索引及源卡必须通过前置核对；其他操作或字段（包括 `title`）整批在首项写入前拒绝，不自动转换成手编卡。 |
| Eagle | 通过绑定库应用该库支持的登记、元数据（含备注）、增改删关系与冻结图包。需要已准备的当前索引；请求合法不证明关系类型、引用或编辑组合在该库可应用。不符合前提时按错误处理，不能绕开适配器改库。 |

能力检查在首项写入前拒绝已知不支持的操作；后续逐项检查旧值等库内前提，后项冲突不会抹掉已生效前项。Eagle 元数据写的是受管资源记录，不同步任意条目的原生标签或注释。`title` 属于资源，`filename` 来自各原件；只改标题不会改文件名或字节。对于没有旧标题的记录，不能用空串、`null` 或文件名伪装旧值。应用后用新进程回读预期变化。

### 锁定登记字节

要将获准的原件字节绑定到请求，在每项 `register` 的顶层填写 `expected_sha256`：无 `sha256:` 前缀的 64 位小写十六进制。可先做一次预检取得实际摘要，经核对后写回 YAML，再运行预检及获准的应用。两阶段均与实际读取的字节比较；任一登记项摘要不匹配，整批在暂存原件和首项写库前拒绝。应用使用执行时验真的私有副本，保留原文件名。

省略该字段仍会计算摘要，但静态预检不是审批快照：应用读取的可能是后来替换的原件。字段钉的是字节，不替代目标库、元数据、版本或写入授权核对。

## 请求字段

请求为单份 UTF-8 YAML 文档，根对象包含 `library_id`、非空的 `operations` 列表，可选 `path_root`。默认以请求文件所在目录为原件根；`path_root` 相对此目录，`source` 相对原件根。使用获准的普通本地原件，来源必须位于原件根内、不经过链接；应用时原件须在目标库外。未知键、重复键、显式 `null`、YAML 别名及标签均拒绝。YAML 的确切引用写 `ID@VERSION` 或 `'ID@VERSION#MEMBER'`（不用 CLI 的 `/MEMBER`；主文件不加 `#main`），ID、版本和成员键以 ASCII 字母或数字开头，其余可含 ASCII 字母、数字及 `._-`。同批先定义，再引用；禁止前向引用和重复定义。

| `action` | 字段及语义 |
| --- | --- |
| `register` | `ref`（确切原件身份）、`source`（本地原件相对路径）；可选 `expected_sha256`（见[锁定登记字节](#锁定登记字节)）、非空 `title`、`tags`、`collections`、`uses`、`body`，均与 `ref`、`source` 同层。内容变化应另用版本。 |
| `metadata-update` | `id`（资源 ID，不带版本）、`expected`（要比对的旧值）、`set`（新值）。两者须显式填写同一组非空字段集，可选字段为 `title`、`tags`、`collections`、`uses`、`body`；`title` 的新旧值都必须非空。列表为无重复字符串，替换整个所填字段。备注用 `body` 字符串，不是 `annotation`。明确清空列表或备注时可用空列表或空字符串，不用 `null`。 |
| `relation-add` | `id`（关系 ID）、`from`、`to`、`type`，可选 `role`、`order`、`terminal`、`evidence`。一般端点须是确切引用；带 `terminal: true` 时，`to` 是终点描述而非进一步可展开的引用，仅静态接受于 `input`、`reference`、`evidence`。实际输入必须给 `role` 和正整数 `order`；其他类型不填 `order`。证据填可回查的实际记录定位，不从图像相似推定输入。 |
| `relation-update` | `id`、至少一个 `to` 或 `role`；这不是重命名、改类型、改顺序或覆盖整条关系的接口。 |
| `relation-remove` | `id`。解除关系，不删除原件；先回读确认关系身份和影响。 |
| `pack-create` | `ref` 为新的图包版本、`members` 为按用途排列的非空列表；每项 `{id, target}`。别名唯一且不是 `main`，目标是确切的已登记原件，不能是嵌套图包。变更成员、指向或顺序时创建新版本。 |

`relation-add` 静态认可的类型为 `input`、`reference`、`version-parent`、`preview-of`、`member`、`selection`、`evidence`、`collection`、`parent`；这不是适配器的写能力清单。图包用 `pack-create`，项目确认用途由[用途选择](organization.md#关系与当前选择)承接，不能用标签或随意添一条关系替代。

## 恢复与对账

批次不是整库事务：逐项准备、先将待执行状态记入本地日志、再写入和回读。检查 `status`、`operations`、`journal`、`reconciliation` 和原因（如有），逐项区分 `applied`、`not-applied`、`conflict`、`unknown`、`not-executed`；后项停止不回滚已经证实生效的前项。

1. 失败、丢回执或输出中断时保留请求、原件、恢复日志和当前库，不自动重试。记录具体库绑定，用新进程只读查询核对索引、资源、关系和可取件状态；仅看索引未变不能排除对象已写但索引未发布。
2. 同一绑定的应用入口遇到未完成日志或既有锁时停止；可对未决项做只读回读，不重放、不自动续跑或清锁。不要把再次带 `--apply` 当只读命令：没有阻塞日志或锁时它可以开始新写入。
3. 只有符合下节边界的 Eagle 登记可记录人工确认。其他情况或证据仍不足时保留 `unknown`，交给库维护方；不要删日志、清锁或换恢复目录绕过阻塞。整库恢复不是 `batch` 的能力。

### Eagle 登记丢回执

保留原日志，用原库和原恢复目录绑定；`--journal` 是该目录下日志文件的绝对路径，`--operation` 是原批次中从 `1` 开始的操作编号。不重新读取 YAML 或原输入文件。默认只读，不写库、缓存或日志；能核实恢复目录绑定时，从活动 Eagle 库核对当前索引、确切对象与原件字节。仅支持丢回执且当前证据可证明已达到原计划的 `register`；错库、错日志、无完整证据或观察已变均拒绝。

```powershell
$reconcile = @('--adapter', 'eagle', '--library', $library, '--library-id', $libraryId,
  'maintenance', 'reconcile-batch', '--recovery-dir', $recovery,
  '--journal', $journal, '--operation', '1', '--json')
resource-records @reconcile
```

核对 `result` 中的 `operation`、`historicalStatus`、`currentEvidence` 和 `notExecutedOperations`。旧版 V1 日志既没有 `origin`、也没有可信的恢复目录绑定时，只读预检可返回 `confirmable: false` 及 `reason`；不核对当前对象，不返回 `currentEvidence` 或 `confirmationValue`，不能应用确认。仅经针对原日志和该项的明确授权，才从刚核对且可确认的结果取 `confirmationValue`，填明操作人及理由：

```powershell
resource-records @reconcile --apply --confirmation-value $value --operator $operator --reason $reason
```

确认会重验当前证据并仅追加本机确认记录；成功时 `result.mode` 为 `confirmed`，`confirmed` 为 `true`。`historicalStatus` 仍为 `unknown`，`receiptRecorded` 仍为 `false`；`journalSha256` 是确认前的日志摘要。不会重放登记或自动执行后项。需要继续时，只为明确未执行的项新建请求，重新核对前提并另取写库授权。

见[隔离示例](examples.md)获取随包输入。
