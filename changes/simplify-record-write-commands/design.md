# Design

本设计定义两个 CLI 的目标接口：如何选择查阅模式、提交业务写入，以及根据返回结果判断实际发生了什么。

## Context

现行行为分别以[决策 CLI](../../skills/decision-records/references/cli-operations.md)和[调查 CLI](../../skills/investigation-report/references/cli-operations.md)为准。新入口借用[资源请求](../../skills/resource-records/references/batch-requests.md)的操作列表和显式应用方式；各领域继续定义自己的操作、数据来源和授权条件。

## Goals / Non-Goals

- 单条和多条写入使用相同的结构化字段。核对完成后，只需提供对象和少量选项的常用动作仍可直接执行。
- 改变的是调用方式。正文仍在 Markdown 中编辑，候选仍需审核后发布；记录、索引和调查来源配置的格式保持不变。

## Decisions

### Intended Change

#### 查阅：按意图选择 show 模式

| 想看什么 | 目标调用 | 数据和选项边界 |
| --- | --- | --- |
| 正式列表 | `show` 或 `show --tag evidence --limit 10` | 从发布索引读取；保留本域的列表筛选、排序和窗口。决策列表默认只看 active。 |
| 搜正式记录 | `show --query "缓存失效"` | 默认搜发布范围内的当前正文；`--in metadata` 搜索索引快照。沿用搜索的 `--match`、筛选、预算和覆盖说明，不提供 offset 分页。 |
| 正式正文 | `show <selector>` | 用完整 ID 或唯一 name 在索引中定位，核对当前文件并返回正文。 |
| 候选列表 | `show --candidate` | 读取候选及其就绪状态（readiness）。 |
| 候选详情 | `show --candidate <selector>` | 只核对选中的候选，保留本域所提供的就绪状态和资源诊断。 |

位置参数始终是身份；关键词显式跟在 `--query` 后。详情不接受搜索、筛选或分页；候选模式只接受可选身份，不与正式查询混用。各模式均支持适用的全局定位参数和 `--json`。调查按 key 查询时，各源独立返回结果或错误。

#### 业务写入：哪些动作保留短命令

| 调用方式 | 两域共有 | 仅决策 |
| --- | --- | --- |
| YAML 和短命令均可 | `publish` | `mark-aligned`、`archive` |
| 只作 YAML action，取代同名写命令 | `new`、`set-relations`、`rename`、`discard` | `evolve`、`reactivate` |

同一动作无论走哪个入口，领域校验和专用确认都相同。调查可用 `publish <id> [其他 ID…]` 共同发布；决策用 `publish <id> --alignment aligned` 或显式选择 `unaligned`。决策的 `mark-aligned <id>` 只选一条，`archive <id> [其他 ID…]` 可选多条；触及 Git 历史门禁时仍需相应确认。

两域都保留独立的 `trace`（遍历关系图）、`check`（检查一致性）、`sync-index`（同步索引，可预演）和 `stage`（按选择与范围写 Git 暂存区）。保留 `help`、`--help`、`--version`。`help show` 按模式给出来源、覆盖和示例；`help batch` 给出最小请求与三种执行模式。

#### batch：校验、预演和执行

```sh
decision-records batch --request-file decision.yaml --json
investigation-report --key team batch --request-file publish.yaml --preflight --json
investigation-report --key team batch --request-file publish.yaml --apply --json
```

请求文件路径相对调用目录解析。三个模式都按 CLI 参数绑定一个领域和一个写目标；调查按[写入来源选择规则](../../skills/investigation-report/references/cli-operations.md#定位与选择)解析，例中的 `team` 必须展开为单源。默认模式只核对定位与请求，不读取目标记录或索引。上述 `decision.yaml` 对应[YAML 参考](yaml-requests.md)中的单条新建，`publish.yaml` 对应其中两份已审核调查的共同发布。

| 模式 | 检查什么 | 能依据结果判断什么 |
| --- | --- | --- |
| 默认 | 静态校验整份请求的结构、动作和字段 | 输入可解析且适用于该域；目标存在、正文就绪和最终关系图仍待核对。 |
| `--preflight` | 读取当前集合，预演一个支持此模式的 action；该项可含多个对象 | 给出预计影响，不写入。两域支持 `publish`、`set-relations`、`rename`；决策另支持 `evolve`、`reactivate`。其他动作或多项请求直接报错。 |
| `--apply` | 先静态校验整份请求，再按序读取当时状态，核对每项领域前提并执行 | 报告实际结果。预计影响不是执行凭据；`--apply` 与 `--preflight` 互斥，也不代替审核和专用确认。 |

需要共同验证最终关系的对象放进**同一个 action**。不同 action 依次执行；遇到失败或结果未知即停，前项不回滚，失败项自身也可能已部分写入。批次结果按从 1 开始的序号保留已执行项的领域结果、诊断及已知或未知的写入情况，并标出未执行项。检查现场后再决定如何恢复，不自动重放。

`batch --json` 使用两域现有的 [version 2 envelope](../../tools/record-cli/protocol.md#通道与-envelope)，外层 `command` 为 `"batch"`。结果区分静态校验、领域预演和应用；只有实际执行的项才能报告写入。请求语法、字段或模式组合错误返回参数错误（2）；领域或系统失败返回 1，已知的部分结果仍在失败 envelope 中；成功返回 0。

### Resulting Impacts

- **直接替换**：本次调整的是两个 skill 的业务子命令，不是项目级维护命令。`list`、`search`、`candidates`、`show-candidate` 统一由 `show` 承担；仅作 YAML action 的写入也一并移除同名子命令，不保留兼容别名。
- **查询输出**：`show --json` 的 `command` 为 `"show"`，按调用时选择的模式解读 `result`。保留的独立命令沿用现有[机器协议](../../tools/record-cli/protocol.md)、退出码及副作用。
- **承接现行决策**：按 [Decision Records](../../skills/decision-records/SKILL.md) 的演进流程处理两条写明旧入口的决策：`261004-project-record-discovery-semantics-into-cli-help` 的来源、覆盖和示例转由 `help show` 承载；`261004-maintain-formal-record-relations-with-shared-input-contract` 的多来源单事务及 before/after 核对转由 `set-relations` action 承载。[复合生命周期](../../docs/decisions/evolve-decision-lifecycle-through-closed-strategies.md)仍由一个 `evolve` 事务负责。
- **列表展示的交界**：本 Change 沿用列表展示，不调整标签预算。`reduce-record-reading-noise` 若先落地，保留其普通输出与完整 JSON 的区别；若后落地，其列表入口应为 `show`，不扩到搜索或详情。

## Risks / Trade-offs

保留发布、对齐和归档，是为了让审核后的单次操作少一步；更名和删除则让对象与专用确认一起接受核对。两种入口应复用同一领域操作，避免确认条件或部分失败的返回逐渐分歧。

## Open Questions

无。
