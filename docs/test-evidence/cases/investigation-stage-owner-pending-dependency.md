### Case INVESTIGATION-STAGE-OWNER-PENDING-DEPENDENCY-001: 保留未选资源 owner 的 pending 删除

Tests:
- `test:0acdc48dd7a68389b4b58df1764b091895e11ecad388f9e77a27f3fc278e77a8`

Tags:
- `investigation-report`

Contract:
- 选择资源消费者暂存时，不自动恢复未选 owner 报告的 pending 删除。

Proves:
- 真实 Git 中 owner 正文已在 pending 删除但工作区存在；共享资源不一致时 all 拒绝，owner 的 pending 删除及工作区字节保持。
