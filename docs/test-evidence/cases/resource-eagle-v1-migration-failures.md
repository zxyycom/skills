### Case RESOURCE-EAGLE-V1-MIGRATION-FAILURES-001: 迁移预演拒绝陈旧固定项摘要

Tests:
- `test:2dd51ef68d1a9c4675b8d8f82aabccb24e5bcf09c44360c9269f557cb4aba4d9`

Tags:
- `resource-records`

Contract:
- 固定项迁移预演必须核对旧整文件摘要。

Proves:
- 对合成 v1 固定项传入不匹配的预期摘要，预演报 `STALE_INDEX`，原件字节不变。
