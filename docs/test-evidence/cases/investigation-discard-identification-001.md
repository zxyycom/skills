### Case INVESTIGATION-DISCARD-IDENTIFICATION-001: 身份删除选择器不回退到同名的其他日期

Tests:
- `test:1f3582ba2a47817bb29d520da0781f7410e5974d644891e49551fee38a400eb3`

Tags:
- `investigation-report`

Contract:
- 共享身份选择器必须精确解析带日期的 ID，不得回退到其他日期上的同名身份。

Proves:
- 直接调用共享选择器：两个不同日期的同名定位项中，完整 ID 加 `.MD` 命中指定记录，不存在的日期 ID 返回错误。
