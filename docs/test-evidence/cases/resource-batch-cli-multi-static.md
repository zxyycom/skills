### Case RESOURCE-BATCH-CLI-MULTI-STATIC-001: 多项批次静态检查身份

Tests:
- `test:c7444c0f86d47de2d42406e3fab23d8747265856a1b7a95674a7947f7b28f9eb`

Tags:
- `resource-records`

Contract:
- 多项登记以批次身份绑定，静态预检不访问库。

Proves:
- 真实 CLI 静态预检两项成功，逐项伪造 request_id 被拒绝，目标库未创建；未执行真实 CLI 写链。
