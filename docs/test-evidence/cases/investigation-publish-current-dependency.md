### Case INVESTIGATION-PUBLISH-CURRENT-DEPENDENCY-001: 普通发布不要求依赖正文可解码

Tests:
- `test:3ae20e79ecb0528db65f97b423681e54516150101fadd6365c3c72e11270b948`

Tags:
- `investigation-report`

Contract:
- 普通 publish 按发布索引使用未选正式依赖，不以其正文可解码性作为门禁。

Proves:
- 私有发布事务选中一个候选，其已索引的正式依赖正文是非法 UTF-8；发布成功生成正式报告，依赖正文与未引用资源的字节保持。
