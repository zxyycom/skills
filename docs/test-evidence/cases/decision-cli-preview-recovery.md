### Case DECISION-CLI-PREVIEW-RECOVERY-001: 决策坏索引的预检与恢复写入分离

Tests:
- `test:dd8167ee60e946904db658bf49899dae20f47daa6ae28a5676281d84a7688e27`

Tags:
- `decision-records`

Contract:
- 全量同步可由有效来源修复损坏的索引；预检不持久化，已恢复的索引无须重写。

Proves:
- 实际坏索引预检后保留原字节，正式事务提交索引，再执行同一同步时无变化且不提交。
