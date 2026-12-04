### Case RECORD-BATCH-STATIC-ATOMIC-001: 决策批次无效晚项使前项不写

Tests:
- `test:ed550800195ab513425394ec298940cce32c7887539e8ea418d36af005a3e843`

Tags:
- `record-rust`

Contract:
- 决策 `batch --apply` 须在首项写入之前拒绝后项的未知字段。

Proves:
- 真实决策 CLI 对有效 new 之后带未知字段的 rename 退出 2，返回 `invalid-request`，错误定位到 operation 2，未创建 `docs` 目录。
