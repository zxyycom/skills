### Case RECORD-BATCH-STOPPED-PREFIX-001: 调查批次失败保留已完成前缀并停止后项

Tests:
- `test:39f57a723606316c903e8d9ca26888e76a50e35ee4d36a00f7cef8affcc8d236`

Tags:
- `record-rust`

Contract:
- 调查批次在领域错误时停止但不回滚已完成项，按输入顺序报告状态。

Proves:
- 真实调查 CLI 先创建候选并改名；第三项使用旧 selector 后退出 1，返回 `batch-stopped`，按顺序为 `applied`、`applied`、`failed`、`not-executed`。最终只剩一张候选卡，卡内完整 ID 为 `261106-kept`。
