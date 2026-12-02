### Case DECISION-STAGE-SCOPE-INDEX-001: index scope 只暂存所选索引投影

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- index scope 只更新所选索引投影，不暂存正文。

Proves:
- 真实决策 CLI index 步骤写入所选索引项，所选正文与未选正文均未进入 pending。
