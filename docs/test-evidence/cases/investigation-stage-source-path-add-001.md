### Case INVESTIGATION-STAGE-SOURCE-PATH-ADD-001: 按索引位置暂存新增报告并按 ID 收集资源

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain scope 从工作区索引的 sourcePath 定位新增报告，按完整 ID 包含其受管 owner 资源。

Proves:
- 真实 Git 中语义路径的新增报告与所选 owner 资源进入 pending；索引 pending 不变、未选报告 pending 保留。
