### Case INVESTIGATION-DISCARD-IDENTIFICATION-002: 身份删除选择器拒绝候选与正式报告同名

Tests:
- `test:1f3582ba2a47817bb29d520da0781f7410e5974d644891e49551fee38a400eb3`

Tags:
- `investigation-report`

Contract:
- 共享身份选择器面对同名的正式与候选 locator 时不能静默选择。

Proves:
- 选择器单元在两个同名不同日期的 locator 中（一个正式、一个候选）验证仅传名称时返回错误。
