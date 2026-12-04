### Case RECORD-BATCH-RENAME-READONLY-001: 调查候选更名预演保持实际路径和字节

Tests:
- `test:7b8f1a9c6446d2b1554c1823a68f97d3543221b3524f262bd0d4e1263dbcdd7e`

Tags:
- `record-rust`

Contract:
- 成功的调查候选更名预演不执行更名。

Proves:
- 真实调查 CLI 建立临时候选后预演更名，退出 0、逐项状态为 `preflight`，原路径字节与目录条目数保持。
