### Case NATIVE-RECORD-DECISION-IDENTITY-001: 正式决策改名保护并改写引用者

Tests:
- `test:ace078cbf203c835d7f02c733fb568d9c7c20c08e23edfc125fcbdd8e2b575fc`

Tags:
- `record-rust`

Contract:
- 正式决策改名应保持未同步的引用者；允许提交后须一致更新索引和源。

Proves:
- 私有事务因引用来源漂移拒绝写入；恢复正文后事务提交，新归档路径出现，引用者正文及其索引关系切换到新 ID。
