### Case RESOURCE-EAGLE-ORIGINAL-IMPORT-PROOF-001: 区分原生导入回执和未结候选验真

Tests:
- `test:a9ebf8f1f8dc16e6ca489a8121109bfb9eb3b8ea943eb13406b19bb76efd6467`
- `test:ebf03a6465429626c2435f208af102a3fccbd1443b1d289d961ec39629933030`

Tags:
- `resource-records`

Contract:
- 库外源的正常导入可凭原生 Add 返回的条目 ID 结算。未结候选复用需要原件流证明，登记标记、可信原名和完整摘要都须匹配。

Proves:
- 对库外源，合成 Add 返回预期 ID，测试观察到零原件读取。换成库内路径后，在新增和原件读取前即拒绝。
- 未结候选由登记标记发现再按 ID 读取；只有旧备注缺失登记名时回退到安全 basename；原名或摘要不符不调用 Add，也不允许重导。
