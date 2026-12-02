### Case RESOURCE-BATCH-DIRECT-APPLY-001: 登记应用不强制摘要

Tests:
- `test:200ac4279589731b51df62b9f48132fcfccd3c9a59925f3490df147bc45101ba`
- `test:c022ee2025f8ea9f24439bc5f80fff29762300efe7f2303b4d6af27df19b5298`

Tags:
- `resource-records`

Contract:
- 自动领号不要求计划摘要；显式单项摘要仍绑定应用和重放。

Proves:
- 未提供摘要时适配器依次准备、提交和观察；顶层单项身份预览摘要可授权应用及重放，不重复导入。
- 重放的公开结果与已保存的回执摘要一致，计划摘要保持不变。
