### Case DECISION-STAGE-BAD-PENDING-001: 索引暂存拒绝已删除的 pending 索引

Tests:
- `test:f4ff48ad89f95e41a332cbdf37d6245e3d75a6dbf722c0374c8706a6796fb3ee`

Tags:
- `decision-records`

Contract:
- 已有 HEAD 索引时 index scope 不将 pending 删除误当成空索引。

Proves:
- 逻辑合成在 H 有索引、P 缺失时拒绝 index scope；在 domain 不生成重建索引的更新。
