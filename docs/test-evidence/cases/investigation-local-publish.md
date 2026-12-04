### Case INVESTIGATION-LOCAL-PUBLISH-001: 普通发布沿用未选依赖的已发布投影

Tests:
- `test:3ae20e79ecb0528db65f97b423681e54516150101fadd6365c3c72e11270b948`

Tags:
- `investigation-report`

Contract:
- 普通 publish 不以未选正式依赖正文的可解码性作为门禁。

Proves:
- 私有发布事务选中一个候选，其已索引的正式依赖正文是非法 UTF-8；发布成功生成正式报告，依赖正文与未引用资源的字节保持。
