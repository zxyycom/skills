### Case NATIVE-RECORD-GATE-FIXTURE-INPUT-001: Rust 测试证明跟踪 Git 忽略的 fixture

Tests:
- `test:1541dc4537b568d092405493b82e0295b61c34005333c312cf54e0c90a5ad34d`

Tags:
- `record-rust`

Contract:
- Cargo 测试的外部 fixture 即使被 Git 忽略，内容变化也必须使对应证明失效。

Proves:
- 私有 Git 仓库内修改被忽略的 Rust fixture 字节后，计划保持增量模式、无未知归属，并将 Cargo 测试判定为 `execute`。
