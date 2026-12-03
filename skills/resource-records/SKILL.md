---
name: resource-records
description: >-
  从 Markdown 记录或 Eagle 库查找资源、追溯版本和素材关系、取回验真文件，
  或用 YAML 请求登记及编辑资源。
metadata:
  version: "26"
---

# Resource Records

先确认目标工作区或库和本次授权。使用同版包的 `bin/resource-records`（Windows 为 `bin/resource-records.exe`）；先核对 `--version` 和 `--help`。第一次使用，从[隔离示例](references/examples.md)跑通；连接现有数据时，按[目标绑定](references/cli-operations.md#绑定目标和授权)选择 Markdown 或 Eagle。

- **Markdown**：用工作区索引找候选、回读源卡核对详情。源卡可描述可变目录或文档入口；`batch` 只改已有资源卡的标签。
- **Eagle**：查询对库只读，须显式绑定[当前固定索引](references/cli-operations.md#eagle-当前索引)，日用只接受索引 schema v2。遇到 `MIGRATION_REQUIRED` 先按错误详情区分原因，不明时先由库维护方[只读诊断](references/cli-operations.md#显式维护恢复与旧归档)，确认固定 v1 才走[显式迁移](references/eagle-write.md#eagle-固定索引迁移)，缺标题则交维护方依据可信来源补正；索引缺失或不可读也先诊断。索引发布须满足[启用门槛](references/eagle-write.md#eagle-写入启用门槛)；所有写入均须取得本次授权。

| 要回答的问题 | 入口 | 核对结果 |
| --- | --- | --- |
| 有哪些候选？这个 ID 指什么？ | [`show`](references/cli-operations.md#show列表筛选搜索详情) 列表、搜索或回读 ID；按适配器选择正文搜索。 | 看命中字段、分页和确切版本；候选不等于已经选用。 |
| 资源索引未收录的 Eagle 条目在哪里？如何操作原生标签或文件夹？ | [原生条目与未登记资源](references/cli-operations.md#eagle-原生条目与未登记资源)。 | 改查原生条目；原生修改不更新资源索引，未受管条目不能通过恢复认领。 |
| 哪个文件是实际输入？还有哪里用了它？ | `trace` 从指定版本／成员追溯；要汇集整版成员关系才加 `--include-members`。 | 区分实际输入与普通参考，检查方向、证据、终点及截断。 |
| 如何把这个版本交给制作工具？ | `fetch` 指定版本，图包按成员取件。 | 直接使用查询返回的确切引用，核对返回的库、引用、SHA-256 和本机缓存位置；缓存副本不是备份。 |
| 首次领号、订正旧值，还是从旧版发后继？ | Eagle 的[版本登记与订正](references/batch-requests.md#eagle-版本登记与订正)；从[隔离示例](references/examples.md#eagle-隔离版本登记)选一份 YAML。 | 订正只改指定版；可选单项库预览，应用仍须写授权。分别核对索引中的确切版本和 Eagle 条目展示。 |
| 索引标题正确，只修 Eagle 条目名称？ | [名称同步维护入口](references/cli-operations.md#显式维护恢复与旧归档)。 | 核对目标、授权及响应；不登记资源演进，也不修改条目注释或索引。 |
| 其他登记与编辑怎么做？ | 按 [YAML 契约](references/batch-requests.md)静态预检，写入已启用且获准后才加 `--apply`。 | 静态预检不绑定库，不证明库内状态；应用后核对逐项回执，结果未知先对账。 |

Markdown 可用逻辑版本指向持续演进的目录或说明；固定历史选用则引用确切版本和成员。查[组织与选择](references/organization.md)区分标签、关系与用户确认，查[记录模型](references/record-model.md)理解源卡。交付时给出目标、确切引用及证据；拒绝、索引不可读或覆盖不足不等于无命中。
