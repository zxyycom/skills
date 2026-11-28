---
name: resource-records
description: >-
  从 Markdown 记录或 Eagle 库查找资源、追溯版本和素材关系、取回验真文件，
  或用 YAML 请求登记及编辑资源。
metadata:
  version: "8"
---

# Resource Records

先确认目标工作区或库和本次授权。使用同版包的 `bin/resource-records`（Windows 为 `bin/resource-records.exe`）；先核对 `--version` 和 `--help`。第一次使用，从[隔离示例](references/examples.md)跑通；连接现有数据时，按[目标绑定](references/cli-operations.md#绑定目标和授权)选择 Markdown 或 Eagle。

| 要回答的问题 | 入口 | 核对结果 |
| --- | --- | --- |
| 有哪些候选？这个 ID 指什么？ | `show` 列表、组合筛选或搜索；有 ID 时直接读详情。 | 看命中字段、分页和确切版本；候选不等于已经选用。 |
| 哪个文件是实际输入？还有哪里用了它？ | `trace` 指定起点、关系类型与方向。 | 区分实际输入与普通参考，检查证据、终点及截断。 |
| 如何把这个版本交给制作工具？ | `fetch` 指定版本，图包按成员取件。 | 核对返回的库、引用、SHA-256 和本机缓存位置；缓存副本不是备份。 |
| 如何登记原件或编辑记录？ | 按 [YAML 契约](references/batch-requests.md)确认适配器支持，再用 `batch` 预检；库写入获准后才用 `--apply`。 | 登记需锁定获准字节时填 `expected_sha256`；静态通过不证明库内状态。逐项核对，并用新进程回读；结果未知先对账。 |

Markdown 可用逻辑版本指向持续演进的目录或说明；固定历史选用则引用确切版本和成员。查[组织与选择](references/organization.md)区分标签、关系与用户确认，查[记录模型](references/record-model.md)理解源卡。交付时给出目标、确切引用及证据；拒绝、索引不可读或覆盖不足不等于无命中。
