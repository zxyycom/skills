### Case RESOURCE-SUCCESSOR-PARENT-CONSISTENCY-001: 显式关系不能覆盖或复制版本前序

Tests:
- `test:6e0d56d9309bcaa426c0dd0c477ed9dd91297106e19f58f79618f134a809ac78`
- `test:9b9047adda34ed80bc08937ddfcf5a51f00beb978fceaf8b27679974a7398ab4`

Tags:
- `resource-records`

Contract:
- 显式 version-parent 与版本内前序相符时只投影一条边，不符时拒绝整个矛盾投影。
- 已确认的旧前序在迁移前后都不是普通的可改关系。

Proves:
- 一致时检查单边及原关系 ID；再添加指向另一前序的边，投影失败并标明冲突类型与后继端点。明确标为迁移旧记录且未声明直接前序时，两条既存历史边保留。
- 对 v1 索引及订正升级后的 v2 索引，删除或改写已确认前序的预览和应用均被拒绝；修订不变，重开仍恰有原始 ID 和目标的一条前序边。
