### Case IR-RESOURCE-DUPLICATE-PROOF-001: 采样相等不作为完整副本证明

Tests:
- `test:f3a970332d50efaac292e989df8c5327880cb368bb49647465eccbecf6281e6f`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 不同路径完全相同的判断须有完整字节确认，采样和预算不足不能作副本结论。

Proves:
- 两个 16 KiB 文本仅在样窗之外一字节不同，预算足够压缩采样但不够完整比较；无副本组，两文件均显示 `Sampled`、`NotChecked`，整体 `complete=false`。
