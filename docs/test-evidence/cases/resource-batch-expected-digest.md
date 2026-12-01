### Case RESOURCE-BATCH-EXPECTED-DIGEST-001: 登记原件摘要不符阻断整批

Tests:
- `test:486924fb0b802b52e6238396b2e40f12e8a91a78703a246928673c51ef6c9dec`

Tags:
- `resource-records`

Contract:
- 可显式绑定预期 SHA-256；值不匹配时预检与应用都拒绝，不能开始任何项。

Proves:
- 以已知摘要验证原件后改 bytes；两入口指出第二项不匹配，应用未调用适配器准备或提交。
