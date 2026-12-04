### Case GATE-SELECTED-PROVIDER-ARGV-001: Definition 把必要 skill 传给生成命令

Tests:
- `test:dc1d1d61df5dbf012db3b7d82d525ac7de719e12e73a62c2681f3115a2e0f176`

Tags:
- `repository-tooling`

Contract:
- 按域选择生成任务时，命令用 `--skill` 逐一传入所需 skill。全量 Gate 或显式选择全量生成时，命令保持全量。

Proves:
- 实际 Gate 定义将 `mcpshell`、`test-evidence` 与 `skill-updater` 的重叠需求合并为去重后的参数。消费者与 `generated-artifacts` 同选，以及全量 Gate，两者的命令均不带 `--skill`。
