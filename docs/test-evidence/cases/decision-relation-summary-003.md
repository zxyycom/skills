### Case DECISION-RELATION-SUMMARY-003: 关系摘要按同一目标解析并去除边缘空白

Tests:
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `decision-records`

Contract:
- 决策关系替换以实际解析的目标绑定边摘要，持久化时去除边缘空白。

Proves:
- 以来源名称、目标名称和摘要目标完整 ID 执行决策关系预检及事务；摘要由 ` reason ` 规范成 `reason`，结果索引及所选来源均含新摘要。
