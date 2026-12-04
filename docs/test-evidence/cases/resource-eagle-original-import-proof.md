### Case RESOURCE-EAGLE-ORIGINAL-IMPORT-PROOF-001: 区分原生导入回执和未结候选验真

Tests:
- `test:19bac6b659de4693de485eaffc53c83d54f3a1575cd88ca9809f76e0bfddeb58`
- `test:a9ebf8f1f8dc16e6ca489a8121109bfb9eb3b8ea943eb13406b19bb76efd6467`

Tags:
- `resource-records`

Contract:
- 导入源不得位于绑定的 Eagle 库内。未结候选复用需要原件流证明，登记标记、可信原名和完整摘要都须匹配。

Proves:
- 库内临时源包含匹配的原件字节，登记仍被拒绝且不发任何 Eagle 请求。
- 未结候选由登记标记发现再按 ID 读取；只有旧备注缺失登记名时回退到安全 basename；原名或摘要不符不调用 Add，也不允许重导。
