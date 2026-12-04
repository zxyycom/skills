### Case IR-RESOURCE-PUBLICATION-ADVISORY-001: 资源压缩提示不阻断调查发布

Tests:
- `test:ca78fed5310a77fc8fbc62ee45e295f227239c07e8e91b524a71016a2fc43680`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 资源压缩风险应作为提示返回，不阻止调查发布或改写资源字节。

Proves:
- 真实 CLI 发布含高压缩率资源的候选成功，`resourceReview` 包含 `resource-high-compressibility`，正式报告和索引出现，资源在原路径且字节原样保留。
