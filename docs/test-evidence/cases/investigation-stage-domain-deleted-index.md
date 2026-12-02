### Case INVESTIGATION-STAGE-DOMAIN-DELETED-INDEX-001: domain 保留 pending 索引删除

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- domain 刷新领域文件但不修复或重写 pending 索引，包含缺失状态。

Proves:
- 真实 Git 已暂存删除调查索引；domain 仍暂存报告和受管资源，索引在 pending 保持删除，工作区索引字节不变。
