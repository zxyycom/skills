# 决策 YAML 写入请求

用 `batch` 向同一个决策集合提交一项或多项有序动作。先按 [CLI 定位与选择](cli-operations.md#定位与选择)选定集合；各动作的审核、授权和领域前提见 [CLI 操作契约](cli-operations.md#操作前提)。

## 校验、预演和执行

在目标工作区运行。下例用随包的[新建候选请求](../examples/new.yaml)；将路径替换为实际安装位置，项目提供维护短命令时优先使用它。先静态校验：

```sh
decision_cli="/absolute/path/to/decision-records/bin/decision-records"
request="/absolute/path/to/decision-records/examples/new.yaml"
"$decision_cli" batch --request-file "$request" --json
```

静态校验通过后，确认请求内容、写入集合和本次创建授权，再执行：

```sh
"$decision_cli" batch --request-file "$request" --apply --json
```

| 模式 | 何时使用 |
| --- | --- |
| 默认 | 校验集合定位和整份请求格式，不读取目标记录或索引。通过只表示输入有效，不证明目标存在、状态就绪或已获授权。 |
| `--preflight` | 读取当前集合，预演恰好一个 `publish`、`set-relations`、`rename`、`evolve` 或 `reactivate` action。一个 action 可以包含多个对象。结果是预计影响，不写入，也不保存执行凭据。 |
| `--apply` | 整份请求静态通过后，按输入顺序用当时的状态核对并执行每项。示例中的 `new` 创建候选；从结果取得完整 ID、路径和 readiness，再完善 Markdown、复核和发布。 |

选择一种执行模式；正式执行重新核对当前状态。已审核并获准执行的常用操作也可以走[短命令](cli-operations.md#业务写入入口)。

执行遇到失败或结果未知即停，已完成项不回滚。用 `--json` 时，返回的 `result.operations` 按从 1 开始的 `index` 报告每项，领域结果位于各项的 `result`。请求解码或定位失败可能没有逐项结果；应用中断时，停止项为 `failed`，后项为 `not-executed`。按[维护恢复](maintenance-recovery.md#中断写入)逐项对账后再决定下一步。

## 请求结构与字段

一个普通文件包含一份 UTF-8 YAML，最大 1 MiB。根对象仅含 `operations`，值为非空列表，列表顺序即执行顺序。每项的 `action` 和输入字段同层，键顺序无关。字段按声明类型填写；例如全数字的 name 或 tag 须加引号，才能按字符串解析。省略未使用的可选字段，不填 `null`。未知键、重复键、YAML 别名和显式类型标签均拒绝。相对请求文件路径从调用目录解析；工作区、集合和执行模式由 CLI 选项指定。

| `action` | 必填字段 | 可选字段 |
| --- | --- | --- |
| `new` | `name`、`title`、`purpose`、`background`、`decision`、`tags` | `relations`、`preflight_alignment` |
| `publish` | `selector`、`alignment` | `keep_unrecorded_history` |
| `set-relations` | `sources` | — |
| `rename` | `selector`、`to` | `rename_recorded_decision` |
| `discard` | `selector` | `delete_recorded` |
| `mark-aligned` | `selector` | — |
| `archive` | `selectors` | `keep_unrecorded_history` |
| `reactivate` | `selector`、`alignment` | — |
| `evolve` | `successors` | `keep_unrecorded_history`、`discard`（一个 selector）；仅指定 `discard` 时可填 `delete_recorded` |

- 身份字段填完整 ID 或 kebab-case name；按当前动作查找目标时，name 必须唯一。`selectors` 为非空、无重复的列表。需要指定完整日期 ID 时，分别遵循[新建](cli-operations.md#创建与继续候选)或[更名](cli-operations.md#更正身份)的日期规则。
- `tags` 为非空、无重复的 kebab-case 字符串列表。`title`、`purpose`、`background`、`decision` 为单行文本，去除首尾空白后各为 4 到 100 个 Unicode 码点；后三项概括候选的目的、背景和采用方向。`alignment` 与 `preflight_alignment` 取 `aligned` 或 `unaligned`；后者只随新建结果预览对齐，不改变候选状态。
- 历史确认字段为布尔值，省略即未确认。按[实际门禁](cli-operations.md#git-历史确认)核对历史、对象和授权后，再提供对应字段的 `true`。

### 关系字段

一条关系含 `type`、`target`（前序完整 ID 或唯一 name），可选 `summary`（只描述这一条边）；同一来源内目标唯一。类型与最终关系图遵循[演进关系规则](decision-record-rules.md#演进关系)。

| 字段位置 | 省略 `relations` | 给出 `relations` 列表 |
| --- | --- | --- |
| `new.relations` | 新候选无前序。 | 设置初始关系。 |
| `set-relations.sources` 的各项 | 缺必填字段。 | 完整替换该来源；`[]` 清空。 |
| `evolve.successors` 的各项 | 保留该后继的既有关系。 | 完整替换该后继；`[]` 清空。 |

`sources` 是非空列表，每项含唯一 `selector` 和 `relations`；例如 `sources: [{selector: retain-evidence, relations: []}]` 完整清空一个已建立来源的关系。`successors` 是非空列表，每项含唯一 `selector` 和 `alignment`，可选 `relations`。需要共同验证最终图的成员放进同一个 action。

## 示例：用同一个 action 建立两个拆分后继

以已建立的活动前序 `retain-evidence` 为起点。先创建两个后继候选、补完正文并审核。将以下内容另存为请求，将示例中的 name 换成所选记录的完整 ID。用 `batch --request-file <path> --preflight` 核对整个拆分事件的关系与预计生命周期，取得覆盖后继建立与前序归档的授权后，用同一路径改为 `--apply` 执行。

```yaml
operations:
  - action: evolve
    successors:
      - selector: retain-raw-samples
        alignment: aligned
        relations:
          - {type: 拆分, target: retain-evidence, summary: 承接原始样本的保留要求}
      - selector: retain-analysis-notes
        alignment: unaligned
        relations:
          - {type: 拆分, target: retain-evidence, summary: 承接分析过程的记录要求}
```
