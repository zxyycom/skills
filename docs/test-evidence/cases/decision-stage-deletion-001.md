### Case DECISION-STAGE-DELETION-001: 选择旧 ID 表达删除而非改名

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- 单选 old ID 表达已同步删除，工具不从未选 replacement 推断身份改名。

Proves:
- 真实 all stage 在同一批删除所选旧正文和索引项，新增和移动所选记录，未选正文与暂存哨兵保持。
