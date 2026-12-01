# 决策与调查报告的 YAML 请求

一个请求描述同一集合中的一项或多项业务写入。先选程序和集合，再填写动作；静态校验、预演与执行方式见[接口设计](design.md#batch校验预演和执行)。

## 从一条决策开始

```yaml
operations:
  - action: new
    name: retain-raw-samples
    title: 保留调查原始样本
    purpose: 让复核者能定位原始输入
    background: 汇总表无法还原每项原始观察
    decision: 保留原件并在报告中标明版本
    tags: [evidence]
```

根对象只有 `operations`，是非空、有序的列表；即使只有一项也用这一种写法。每项的 `action` 和输入字段同层，字段顺序无关。动作名用 kebab-case，多词字段用 snake_case。工作区、来源和执行开关属于 CLI。

请求是单份 UTF-8 YAML，最大 1 MiB。字段按声明的类型填写；未知键、重复键、错域字段、显式 `null`、别名及显式 YAML 类型标签均拒绝。`new` 创建候选后，按返回的路径编辑 Markdown 正文，审核后再发布。

## 动作字段

除 `action` 外，各项只接受下列字段；“—”表示无。表中的身份字段与嵌套列表在下一节说明。

| action | 适用域 | 必填 | 可选 |
| --- | --- | --- | --- |
| `new` | 决策 | `name`、`title`、`purpose`、`background`、`decision`、`tags` | `relations`、`preflight_alignment` |
| `new` | 调查 | `name`、`title`、`question`、`tags` | `relations`、`formed_at` |
| `publish` | 决策 | `selector`、`alignment` | `keep_unrecorded_history` |
| `publish` | 调查 | `selectors` | — |
| `set-relations` | 两域 | `sources` | — |
| `rename` | 决策 | `selector`、`to` | `rename_recorded_decision` |
| `rename` | 调查 | `selector`、`to` | `rename_recorded_report` 或 `rename_recorded_candidate`，按对象选择 |
| `discard` | 两域 | `selector` | `delete_recorded`；仅调查可另填 `delete_owned_resources` |
| `mark-aligned` | 决策 | `selector` | — |
| `archive` | 决策 | `selectors` | `keep_unrecorded_history` |
| `reactivate` | 决策 | `selector`、`alignment` | — |
| `evolve` | 决策 | `successors` | `keep_unrecorded_history`、`discard`（一个 selector）；仅指定 `discard` 时可填 `delete_recorded` |

### 身份、元数据与确认

- `selector` 用完整 ID 或当前选择范围内唯一的 name；`selectors` 是非空、无重复的列表。`name`（新建）和 `to`（更名目标）可用 kebab-case 名或符合本域日期规则的完整 ID。
- `tags` 是非空、无重复的 kebab-case 字符串列表。决策的 `purpose`、`background`、`decision` 是三项摘要；`alignment` 与 `preflight_alignment` 取 `aligned` 或 `unaligned`。后者只用于新建时预览对齐选择，不设置候选状态。
- 调查的 `formed_at` 是带时区、无小数秒的 RFC 3339 字符串；省略则取本次 UTC 时间。
- `keep_*`、`rename_recorded_*`、`delete_*` 是该项的布尔确认，省略即未确认。按实际门禁核对历史、身份或自有资源及授权后，再填写表中对应的确切字段。

### 关系：省略、替换、清空

关系对象含 `type`、`target`（前序完整 ID 或唯一 name），可选 `summary`（这条边的摘要）。同一来源内的目标唯一。关系类型及最终图分别遵循[决策规则](../../skills/decision-records/references/decision-record-rules.md#演进关系)和[调查规则](../../skills/investigation-report/references/investigation-report-contract.md#认识演进关系)。

| 在哪里填 `relations` | 省略时 | 显式给列表时 |
| --- | --- | --- |
| `new` 的顶层字段 | 新候选无前序 | 作为候选的初始关系。 |
| `set-relations.sources` 的每一项 | 缺必填字段，请求无效 | 完整替换该来源的关系；`[]` 清空。 |
| `evolve.successors` 的每一项 | 保留该后继原有关系 | 完整替换该后继的关系；`[]` 清空。 |

`sources` 是非空列表，每项含 `selector`、`relations`，每个来源只列一次。例如 `sources: [{selector: report-a, relations: []}]` 表示显式清空这一来源。`successors` 也是非空列表，每项含 `selector`、`alignment`，可另带 `relations`。替换后的图仍须满足本域约束。

## 示例：分两步起草和共同发布

调查的两份候选可以依次创建。这里固定形成时间，因此第二项能按完整 ID 引用第一项。

```yaml
operations:
  - action: new
    name: index-baseline
    title: 首次测量索引查询耗时
    question: 固定样本的首次查询耗时是多少？
    formed_at: "2026-11-20T09:00:00Z"
    tags: [index]
  - action: new
    name: recheck-index-latency
    title: 复查索引查询耗时
    question: 缓存失效能否解释这次变慢？
    formed_at: "2026-12-01T09:00:00Z"
    tags: [index]
    relations:
      - {type: 复查, target: 261120-index-baseline, summary: 用相同样本复测基线}
```

补完两份正文并审核后，另发下面的请求。这里是一个 `publish` 的两个目标：工具共同校验最终图，而不是先发布第一份再尝试第二份。

```yaml
operations:
  - action: publish
    selectors: [261120-index-baseline, 261201-recheck-index-latency]
```

## 示例：同一次演进中的两个后继

若一条决策拆为两条，且两个后继均已就绪，在同一个 `evolve` 中分别写明它们的对齐状态和承接关系：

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
