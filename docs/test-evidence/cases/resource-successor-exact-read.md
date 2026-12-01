### Case RESOURCE-SUCCESSOR-EXACT-READ-001: 确切查询保留版本资料和取件身份

Tests:
- `test:f6e5c40b7447f776edd436278d42c650436df5d6ca07eeba9f626f45f57f68b8`

Tags:
- `resource-records`

Contract:
- 不同版本即使共享原件也须可独立检索、查看和取件；冻结包成员保留所请求的身份。

Proves:
- 对五个确切端点逐一断言标题、快照、当前标记、检索命中和取出字节；冻结包成员顺序及首项取件摘要与已知原件相符。
