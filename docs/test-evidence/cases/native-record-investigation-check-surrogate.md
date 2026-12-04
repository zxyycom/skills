### Case NATIVE-RECORD-INVESTIGATION-CHECK-SURROGATE-001: 调查所选来源拒绝孤立代理项

Tests:
- `test:9c979d64a6f98c956b0144db89dea2ddd8d00dc28469fbc6e532866a61acb180`

Tags:
- `record-rust`

Contract:
- 调查 Markdown 所选来源中的孤立 UTF-16 代理项应被明确拒绝。

Proves:
- 正式报告标题含 `\ud800` 时，选定检查返回 `unsupported-unpaired-surrogate`。
