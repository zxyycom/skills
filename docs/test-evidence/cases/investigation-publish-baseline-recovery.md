### Case INVESTIGATION-PUBLISH-BASELINE-RECOVERY-001: 已有正式报告但缺失发布索引时不得发布

Tests:
- `test:e7b78c4dfa7dd31f886259b9f840ee151ea77fdd637dfd2c4741d97c2ab8429d`

Tags:
- `investigation-report`

Contract:
- 已有正式来源而发布索引缺失时，调查 publish 不得隐式使用空基线。

Proves:
- 真实 CLI 返回退出 1 和 `index-missing`；既有正式来源和候选原文不变，没有创建测试检查的目标正式文件或索引。
