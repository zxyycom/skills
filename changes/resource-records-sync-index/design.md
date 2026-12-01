# Design

从单项登记恢复的边界出发，为显式同步确定数据来源和操作范围。

## Context

Eagle 的日常读取面向固定 ID；已知登记请求可按登记键核实并复用原件。Markdown 已有检查和重建派生索引的维护入口。见[命令契约](../../skills/resource-records/references/cli-operations.md)和[续登记契约](../../skills/resource-records/references/batch-requests.md)。

## Goals / Non-Goals

本草案记录独立的 CLI 需求；不把同步能力塞进伴随插件，也不在本轮提供新命令或实施任务。

## Decisions

### Intended Change

拟提供 `sync-index`，先明确要处理的是未发布的受管登记、其他可验证差异，还是更广的索引恢复。

### Resulting Impacts

后续须定义权威来源、差异展示、实际写入授权和回读依据；不能从图片字节凭空恢复标题、版本或关系。

## Risks / Trade-offs

全库扫描和指定条目修复的成本与证明能力不同；不能把无法判定归属的手工导入项当作已登记资源。

## Open Questions

先支持哪种适配器？是否需要只读预演、按条目同步或全库扫描？哪些差异允许自动修复，哪些须报告冲突？
