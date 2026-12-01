### Case DECISION-EVOLVE-GROUPED-COMPLETE-REPLACEMENT-001: 关系覆盖与拆分最终事件分别验证

Tests:
- `test:aaf43f58a0dda90e6a34e61ac840bef948dc1c219d37e2298a4b3b2e1534d5ca`
- `test:c4f68b6f910843204ea7ed757acb56c82e9282aac5777faf3e8824884a418f21`

Tags:
- `decision-records`

Contract:
- evolve 保留未声明关系覆盖的后继并允许显式清空；拆分最终事件须选全后继。

Proves:
- 解码两个后继时，省略 relations 的后继不产生替换，显式 relations: [] 的后继产生空替换。
- 独立领域预检拒绝遗漏既有拆分后继并保持来源及索引字节；不说明清空一定可通过某个最终图的领域校验。
