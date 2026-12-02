### Case INVESTIGATION-STAGE-DOMAIN-RESOURCE-DELETION-001: stage --scope domain stages owner resource deletions and ignores other owners

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- domain scope 接纳所选 owner 的受管理资源删除，并保留未选 owner pending。

Proves:
- 真实 Git 中选中 owner 的 remove.txt 从 pending 删除，而未选 owner 的 staged OID 保持。
