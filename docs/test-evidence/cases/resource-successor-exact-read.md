### Case RESOURCE-SUCCESSOR-EXACT-READ-001: 确切查询保留版本资料和取件身份

Tests:
- `test:f6e5c40b7447f776edd436278d42c650436df5d6ca07eeba9f626f45f57f68b8`

Tags:
- `resource-records`

Contract:
- 不同版本即使共享原件也须可独立检索、查看和取件，返回请求本身的确切引用。

Proves:
- 对旧版本、跨 ID 复用原件的后继和更换原件的当前版本，分别验证详情标题、快照、当前标记与唯一检索命中；取件回传请求引用和预期摘要，落盘字节等于各自的已知原件。
