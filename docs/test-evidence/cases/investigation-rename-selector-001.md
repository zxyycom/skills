### Case INVESTIGATION-RENAME-SELECTOR-001: 调查改名共用的选择器支持精确日期 ID

Tests:
- `test:1f3582ba2a47817bb29d520da0781f7410e5974d644891e49551fee38a400eb3`

Tags:
- `investigation-report`

Contract:
- 身份选择器不把缺失日期 ID 降级为名称，也不静默选择同名来源。

Proves:
- 直接调用共享选择器：两条定位项同名而日期不同，完整 ID 加 `.MD` 命中指定记录，缺失的日期 ID 和有歧义的名称均返回错误。
