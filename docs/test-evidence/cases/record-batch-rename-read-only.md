### Case RECORD-BATCH-RENAME-READONLY-001: 候选更名预演保持实际路径和字节

Tests:
- `test:7b8f1a9c6446d2b1554c1823a68f97d3543221b3524f262bd0d4e1263dbcdd7e`

Tags:
- `record-rust`

Contract:
- 合格的单项更名预演输出预计影响，不执行更名。

Proves:
- 两域真实 CLI 新建临时候选后预演更名，逐项状态为 preflight、changed 为 false，原路径字节与目录条目数不变。
