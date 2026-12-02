### Case DECISION-STAGE-ADDITION-001: 单选新 ID 表达 addition 而非改名

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- 选择新 ID 表达新增而不隐式处理未选旧 ID。

Proves:
- 同一真实 Git all 操作暂存新增记录；未选记录即使工作区标题不同，pending 正文和索引投影仍为旧值。
