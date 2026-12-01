### Case DECISION-CANDIDATE-PREFLIGHT-001: Lifecycle preflight 只读且要求 body-ready candidate

Tests:
- `test:6f90a363b908a665b8dabd54abe86b6c92b8b67c389970a16dfdb67192a8739d`

Tags:
- `decision-records`

Contract:
- publish 预检要求正文 ready，且预检不写入来源和索引。

Proves:
- 真实短 publish --preflight 与对应 batch 对未完成候选都拒绝，正文补全后的预演结果相同且候选与发布索引逐字节不变。
- 两种执行入口报告等价领域结果，实际建立同一身份并索引为 aligned；再次发布均拒绝且既有正文和索引字节不变。
