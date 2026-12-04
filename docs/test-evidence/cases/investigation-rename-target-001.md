### Case INVESTIGATION-RENAME-TARGET-001: 调查改名目标日期取 formedAt 的 UTC 日

Tests:
- `test:615c1fab83b229531ecadd44efc728751167690045016ecd4fc076c1e209e3b3`

Tags:
- `investigation-report`

Contract:
- 调查 rename 的目标日期必须匹配 formedAt 的 UTC 日，名称目标自动采用该日期。

Proves:
- 调查 `target_identity` 单元覆盖跨 UTC 日的名称自动日期、带 `.MD` 的完整 ID 和错误日期拒绝。
