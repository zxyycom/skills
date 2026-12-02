### Case DECISION-STAGE-BOOTSTRAP-001: Stage 构建第一份决策集合投影

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- 没有 HEAD 时 all scope 只暂存所选已发布对象与其索引投影。

Proves:
- 无首提交与既有 Git index 时，真实 CLI index 只暂存所选投影；随后 domain 暂存该正文，未选记录不进入 pending。
