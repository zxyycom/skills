### Case INVESTIGATION-STAGE-DOMAIN-PRESERVE-INDEX-001: domain 暂存正文时保留 pending 索引字节

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain scope 暂存所选来源时不刷新 pending 索引投影。

Proves:
- 真实 domain 批次暂存所选正文和资源，保持既有 pending 索引的原始字节。
