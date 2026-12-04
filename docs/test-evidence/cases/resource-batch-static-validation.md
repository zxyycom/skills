### Case RESOURCE-BATCH-STATIC-VALIDATION-001: 资源批次解析拒绝前向引用、无效图包别名和冲突顺序

Tests:
- `test:d04e448467d44907f57a46ac9ce32c0228556fe8464877c8c38e19a1faa77f39`

Tags:
- `resource-records`

Contract:
- 批内目标应在使用前可解析；同一文件端点的 `#` 和 `/` 拼写不得绕过输入顺序唯一性。

Proves:
- 直接调用 YAML 请求解析器，分别对前向依赖、不存在的图包成员及 `A@v1#main`、`A@v1/main` 的同序号输入边报告错误。
