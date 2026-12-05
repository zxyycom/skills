### Case TEST-EVIDENCE-PROJECT-OUTPUT-SAFETY-001: 项目生产器保留已有的独占输出

Tests:
- `test:cdc6923508368602546380746e66f91e7bb63e800a70dfb1911c78e70a351507`

Tags:
- `repository-tooling`

Contract:
- 快照导出必须独占创建请求路径，已有目标不得被覆盖。

Proves:
- 导出请求的路径已有内容时，直接报告独占输出冲突，已有输出字节保持不变。
