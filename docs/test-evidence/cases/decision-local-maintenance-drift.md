### Case DECISION-LOCAL-MAINTENANCE-DRIFT-001: 决策改名改写正式引用者前核对来源当前性

Tests:
- `test:ace078cbf203c835d7f02c733fb568d9c7c20c08e23edfc125fcbdd8e2b575fc`

Tags:
- `decision-records`

Contract:
- 正式改名不能覆盖需要改写的引用者未同步正文。

Proves:
- 事务拒绝已漂移的引用者，保持其字节及索引且不产生新归档路径；恢复正文后事务提交。
