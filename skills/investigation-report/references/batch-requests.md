# 调查报告 YAML 写入请求

用 `batch` 向同一个调查集合提交一项或多项有序动作。先按 [CLI 定位与选择](cli-operations.md#定位与选择)确定写入来源；使用 key 时必须展开为恰好一个来源。各动作的审核、授权和领域前提见 [CLI 操作契约](cli-operations.md#操作前提)。

## 校验、预演和执行

在目标工作区运行。下例用随包的[新建候选请求](../examples/new.yaml)；将路径替换为实际安装位置，项目提供维护短命令时优先使用它。先静态校验：

```sh
investigation_cli="/absolute/path/to/investigation-report/bin/investigation-report"
request="/absolute/path/to/investigation-report/examples/new.yaml"
"$investigation_cli" batch --request-file "$request" --json
```

静态校验通过后，确认请求内容、写入集合和本次创建授权，再执行：

```sh
"$investigation_cli" batch --request-file "$request" --apply --json
```

| 模式 | 何时使用 |
| --- | --- |
| 默认 | 校验写入来源和整份请求格式，不读取目标报告或索引。通过只表示输入有效，不证明目标存在、状态就绪或已获授权。 |
| `--preflight` | 读取当前集合，预演恰好一个 `publish`、`set-relations` 或 `rename` action。一个 action 可以包含多个对象。结果是预计影响，不写入，也不保存执行凭据。 |
| `--apply` | 整份请求静态通过后，按输入顺序用当时的状态核对并执行每项。示例中的两个 `new` 依次创建候选；用结果中的完整 ID、路径和 readiness 继续完善 Markdown 与必要资源。 |

选择一种执行模式；正式执行重新核对当前状态。已审核并获准执行的常用操作也可以走[短命令](cli-operations.md#业务写入入口)。

执行遇到失败或结果未知即停，已完成项不回滚。用 `--json` 时，返回的 `result.operations` 按从 1 开始的 `index` 报告每项，领域结果位于各项的 `result`。请求解码或定位失败可能没有逐项结果；应用中断时，停止项为 `failed`，后项为 `not-executed`。按[维护恢复](maintenance-recovery.md#中断写入)逐项对账后再决定下一步。

## 请求结构与字段

一个普通文件包含一份 UTF-8 YAML，最大 1 MiB。根对象仅含 `operations`，值为非空列表，列表顺序即执行顺序。每项的 `action` 和输入字段同层，键顺序无关。字段按声明类型填写；例如全数字的 name 或 tag 须加引号，才能按字符串解析。省略未使用的可选字段，不填 `null`。未知键、重复键、YAML 别名和显式类型标签均拒绝。相对请求文件路径从调用目录解析；工作区、来源和执行模式由 CLI 选项指定。

| `action` | 必填字段 | 可选字段 |
| --- | --- | --- |
| `new` | `name`、`title`、`question`、`tags` | `relations`、`formed_at` |
| `publish` | `selectors` | — |
| `set-relations` | `sources` | — |
| `rename` | `selector`、`to` | `rename_recorded_report` 或 `rename_recorded_candidate`，按对象选其一 |
| `discard` | `selector` | `delete_recorded`、`delete_owned_resources` |

- 身份字段填完整 ID 或 kebab-case name；按当前动作查找目标时，name 必须唯一。`selectors` 为非空、无重复的列表。新建的 `name` 和更名目标 `to` 若填完整日期 ID，日期须等于报告形成时间的 UTC 日。
- `title` 和 `question` 为非空、不含 U+0000–U+001F 且无首尾空白的单行文本。`tags` 为非空、无重复的 kebab-case 字符串列表。`formed_at` 是带时区、精确到秒的 RFC 3339 字符串，例如 `"2026-11-20T09:00:00Z"`；省略则取本次 UTC 时间。
- 确认字段为布尔值，省略即未确认。按[删除与身份更正](cli-operations.md#删除与身份更正)核对 Git 历史、对象、资源影响和授权后，再提供对应字段的 `true`。

### 关系字段

一条关系含 `type`、`target`（前序完整 ID 或唯一 name），可选 `summary`（只描述这一条边）；同一来源内目标唯一。类型与最终关系图遵循[认识演进关系](investigation-report-contract.md#认识演进关系)。

- `new.relations` 省略时没有前序；给出列表时，作为候选的初始关系。
- `set-relations.sources` 是非空列表，每项含唯一 `selector` 和必填的 `relations`。列表完整替换该正式来源的关系；例如 `sources: [{selector: index-baseline, relations: []}]` 显式清空。需要共同验证最终图的来源放进同一个 action。

## 示例：一次发布有前序关系的两份报告

[新建候选请求](../examples/new.yaml)固定两份报告的形成时间，第二项按完整 ID 引用第一项。用 `--apply` 创建候选后，先补完两份报告的正文及判断所需的资源，并分别审核。将下面的发布请求另存为文件。两份报告放在同一个 `publish` 的 `selectors` 中，共同校验最终关系图并发布索引。

```yaml
operations:
  - action: publish
    selectors: [261120-index-baseline, 261201-recheck-index-latency]
```

如需预演，用 `batch --request-file <path> --preflight`，或直接用 `publish 261120-index-baseline 261201-recheck-index-latency --preflight`。核对预计结果并确认两份报告都获准建立后，选一种入口执行：同一请求改用 `--apply`，或从短命令去掉 `--preflight`。
