### Case IR-RESOURCE-SCAN-BUDGET-001: 读取预算不足明确报告覆盖不完整

Tests:
- `test:38d74c20e42835dadfc5f2351c50d8284f562d3610615211da0bca5d881948de`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 资源内容检查受读取预算约束，预算不足不能冒充完整检查。

Proves:
- 对 64 KiB 文本仅给 32 字节预算，扫描返回 `complete=false`、一个跳过文件及 `resource-inspection-incomplete`，预留量不超预算。
