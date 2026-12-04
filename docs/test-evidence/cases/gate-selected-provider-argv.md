### Case GATE-SELECTED-PROVIDER-ARGV-001: Definition 把必要 skill 传给生成命令

Tests:
- `test:dc1d1d61df5dbf012db3b7d82d525ac7de719e12e73a62c2681f3115a2e0f176`

Tags:
- `repository-tooling`

Contract:
- selected 生成 provider 命令显式重复 --skill 传入必要域；非 selected 模式与明确全量生成保持全量命令。

Proves:
- 从实际 Definition 检查 mcpshell、test-evidence 与 skill-updater 的重复输入合并到必要 skill 的精确 argv；generated-artifacts 与消费者同选时仍保持全量命令，full 同样不带 --skill。
