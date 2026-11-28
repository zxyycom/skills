### Case RESOURCE-EAGLE-INITIALIZE-001: 初始化歧义与回执边界

Tests:
- `test:01c8bc236ec106ca2470c76b72f92a37b28f263c70adeb1c5ba5c1db178fd8ae`
- `test:5aae933c488a6a6f7a4c0fce906c63d99e220847a5061f24b552ea03da322e9c`

Tags:
- `resource-records`

Contract:
- 只有可确认目标可以初始化；空库预演不写，非空歧义不猜，丢回执不得二次导入。

Proves:
- 对比空库、非空、回执丢失前后是否实际应用；检查新 adapter 可见性与库内新增次数。
