### Case RESOURCE-SUCCESSOR-RESERVED-TAGS-001: 业务标签不得冒充 Eagle 存储标识

Tests:
- `test:596b023798e9b10082cb3a7901414aa61d92fbc095fadcc252f2930c874c7a3c`

Tags:
- `resource-records`

Contract:
- 首次自动登记不能用普通请求写入 Eagle 的索引、导入、登记或种子标签。

Proves:
- 提供保留标签或保留前缀的大小写变体时，预览和应用均报告保留标签，索引修订不变，也没有导入意图、Add 或索引替换。
