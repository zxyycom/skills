### Case DECISION-STAGE-PUBLISHED-ONLY-001: 索引暂存只消费发布投影

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- index scope 消费选中的发布索引投影，不要求读取正文。

Proves:
- 真实决策 CLI 的 index 步骤仅暂存所选索引投影，工作区正文不进入 pending。
