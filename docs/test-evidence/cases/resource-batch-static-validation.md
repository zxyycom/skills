### Case RESOURCE-BATCH-STATIC-VALIDATION-001: 拒绝无效写入请求

Tests:
- `test:d04e448467d44907f57a46ac9ce32c0228556fe8464877c8c38e19a1faa77f39`

Tags:
- `resource-records`

Contract:
- YAML 结构及批内引用、顺序和冲突必须在应用前校验。

Proves:
- 直接构造无效字段、YAML 语法扩展、前向引用、图包与冲突请求，检查各自诊断。
