### Case INVESTIGATION-CLI-SELECTED-SYNC-001: 调查选择同步保留未选发布修订

Tests:
- `test:b57fb8c86345ac03e9f0f5bd132527c69b17a5974afa552b5ed24e5d8866437f`

Tags:
- `investigation-report`

Contract:
- 选定同步从可信发布基线更新所选来源，不偷偷发布未选来源的改动。

Proves:
- 直接运行调查选定同步事务，所选报告提交后，另一个已编辑报告的索引状态和来源修订仍等于先前基线。
