### Case GATE-RECEIPT-PUBLICATION-FAILURE-001: 失败的运行或发布不能产生成功收据

Tests:
- `test:32e8a1d8c2f5eda83ac363f5b94dbbc07a586abdb312b4c2702032ff88edd390`
- `test:5d54646d5e0fb8e28461dd0f04f9c3dc45606d0604364af5a35abf99a0249ac0`
- `test:e27d8dea28b7eb4e361e79e2c315cac72ce5059f16192e4390c91035bb2182fc`

Tags:
- `repository-tooling`

Contract:
- 增量 Gate 只在整轮及应执行的检查全部通过、结束快照可用且缓存写入成功后报告收据已发布。

Proves:
- 移除 Novel Cards 的收据会同时选中领域检查及其生成前置。只报告领域检查通过时，发布返回 `check-not-passed`；两项都通过后才发布。
- 即使所有检查都列为通过，整轮失败仍返回 `check-not-passed`。结束采集失败返回 `snapshot-unavailable`；两种情形均未创建缓存目录。
- 普通文件占据缓存目录时，发布返回 `publication-failed`，原文件内容未变。
