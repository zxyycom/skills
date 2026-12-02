### Case RESOURCE-EAGLE-V1-MIGRATION-FAILURES-001: 迁移区分未发生与未知结果

Tests:
- `test:b94d5d1a35c86da749cf075554e975d0b2daeb95b749498086e316b286866e69`

Tags:
- `resource-records`

Contract:
- 固定项迁移必须核对旧整文件摘要；写后独立回读区分明确未替换与结果未知。

Proves:
- 合成固定项摘要漂移时拒绝发布；已拒绝且确认旧内容时报未应用，无确认回执且旧内容仍可见时报告未知。
