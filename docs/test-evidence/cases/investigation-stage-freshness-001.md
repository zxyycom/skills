### Case INVESTIGATION-STAGE-FRESHNESS-001: domain 暂存拒绝所选来源未同步漂移

Tests:
- `test:c8203f2eae004a268ce5da5403f6331e919305a2ed806abf68ccb19de53c206f`

Tags:
- `investigation-report`

Contract:
- domain stage 拒绝所选报告相对发布索引的未同步来源变化。

Proves:
- IR 来源验收逻辑分别输入正文改动和发布字段改动，均返回 StaleIndex；该节点不执行 Git 或验收真实 pending。
