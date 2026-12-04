### Case RESOURCE-SUCCESSOR-PLAN-BYTES-001: 带源文件的后继计划仅按批准摘要应用

Tests:
- `test:621c5579ebe5d8b001e8dd2dac843b8cc0c16bbe43dce7cfab164f0129ba6eeb`

Tags:
- `resource-records`

Contract:
- 有外部源文件的后继换件需以被审摘要约束应用；重试也不放行变更的文件。

Proves:
- 适配器记录预览未提交且公开结果不泄露私有字段；准备阶段读取独立暂存副本，确认合法摘要时提交并回读；源文件改变后用原摘要仅准备、不提交，即使标记为 replay。
