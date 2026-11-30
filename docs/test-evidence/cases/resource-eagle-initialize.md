### Case RESOURCE-EAGLE-INITIALIZE-001: 初始化歧义与回执边界

Tests:
- `test:01c8bc236ec106ca2470c76b72f92a37b28f263c70adeb1c5ba5c1db178fd8ae`
- `test:5aae933c488a6a6f7a4c0fce906c63d99e220847a5061f24b552ea03da322e9c`

Tags:
- `resource-records`

Contract:
- 此 Case 仅刻画旧指针测试夹具的初始化与歧义处理；普通 CLI 不支持创建旧指针，也不能据此推断显式固定索引试验可重试。

Proves:
- 旧夹具对比空库、非空、回执丢失前后是否实际应用，检查重开后的可见性与夹具新增次数。这里的二次请求拒绝不证明实际试验 seed 导入可安全重放。
