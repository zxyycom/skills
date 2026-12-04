---
name: resource-records
description: >-
  从 Markdown 记录或 Eagle 库查找资源、追溯版本和素材关系、取回验真文件，
  或用 YAML 请求登记及编辑资源。
metadata:
  version: "31"
---

# Resource Records

先确认目标工作区或库和本次授权。以下是同版包的原生 `bin/resource-records`（Windows 为 `bin/resource-records.exe`）用法；先核对 `--version` 和 `--help`。若经项目 wrapper 调用，先看该入口允许哪些命令和如何绑定。查询已有记录时直接按[目标绑定](references/cli-operations.md#绑定目标和授权)选择 Markdown 或 Eagle；只想学习请求写法时用[隔离示例](references/examples.md)，不需要先建库、导入或发布。

- **Markdown**：用工作区索引找候选、回读源卡核对详情。源卡可描述可变目录或文档入口；`batch` 只改已有资源卡的标签。
- **Eagle**：绑定[库外主索引](references/cli-operations.md#eagle-当前索引)，可离线查询和编辑元数据；按意图区分 Eagle 原生操作和 [Windows 原件服务的会话权限](references/eagle-write.md#eagle-写入启用门槛)。若程序帮助没有 `--index-path` 及顶层 `sync`、`restore`，改读该程序同版说明。

| 要回答的问题 | 入口 | 核对结果 |
| --- | --- | --- |
| 有哪些候选？这个 ID 指什么？ | [`show`](references/cli-operations.md#show列表筛选搜索详情) 列表、搜索或回读 ID；按适配器选择正文搜索。 | 看命中字段、分页和确切版本；候选不等于已经选用。 |
| 资源索引未收录的 Eagle 条目在哪里？如何操作原生标签或文件夹？ | [原生条目与未登记资源](references/cli-operations.md#eagle-原生条目与未登记资源)。 | 改查原生条目；原生修改不更新资源索引，未受管条目不能通过恢复认领。 |
| 哪个文件是实际输入？还有哪里用了它？ | `trace` 从指定版本／成员追溯；要汇集整版成员关系才加 `--include-members`。 | 区分实际输入与普通参考，检查方向、证据、终点及截断。 |
| 如何把这个版本交给制作工具？ | `fetch` 指定版本，图包按成员取件。 | 直接使用查询返回的确切引用，核对返回的库、引用、SHA-256 和本机缓存位置；缓存副本不是备份。 |
| 首次领号、订正旧值，还是从旧版发后继？ | Eagle 的[版本登记与订正](references/batch-requests.md#eagle-版本登记与订正)；从[隔离示例](references/eagle-examples.md#eagle-隔离版本登记)选一份 YAML。 | 订正只改指定版；应用须写授权，含 `source` 的请求会真实导入，保存不等于发布。 |
| 其他登记与编辑怎么做？ | 按 [YAML 契约](references/batch-requests.md)静态预检；需要对照主索引时显式绑定。获准后才加 `--apply`。 | 核对逐项回执；预检不证明 Eagle 状态，结果未知先对账。 |
| 提交固定副本、确认、更新展示，还是换机恢复？ | [显式发布与恢复](references/eagle-write.md#显式发布与恢复)：`sync` 提交，`sync --confirm` 只确认，`sync --display` 确认后更新展示，`restore` 恢复主 JSON。 | 分别交付本地保存、固定副本受理或确认、以及条目展示结果。 |
| 索引标题正确，只修 Eagle 条目名称？ | [名称同步维护入口](references/cli-operations.md#显式维护恢复与旧归档)。 | 核对目标、授权及响应；不登记资源演进，也不修改条目注释或索引。 |

Markdown 可用逻辑版本指向持续演进的目录或说明；固定历史选用则引用确切版本和成员。查[组织与选择](references/organization.md)区分标签、关系与用户确认，查[记录模型](references/record-model.md)理解源卡。交付时给出目标、确切引用及证据；拒绝、索引不可读或覆盖不足不等于无命中。
