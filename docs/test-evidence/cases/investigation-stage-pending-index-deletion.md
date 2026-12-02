### Case INVESTIGATION-STAGE-PENDING-INDEX-DELETION-001: 拒绝以已删除的 pending 索引组合

Tests:
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`
- `test:f4ff48ad89f95e41a332cbdf37d6245e3d75a6dbf722c0374c8706a6796fb3ee`

Tags:
- `investigation-report`

Contract:
- index scope 不得从 HEAD 重建已在 pending 删除的索引。

Proves:
- 合成逻辑在 H 仍有索引而 P 已删除时拒绝 index，不从 H 重建；独立真实 IR index 节点验证共享发布层的选择性刷新与未选暂存保护。
