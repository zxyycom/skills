### Case DECISION-STAGE-MOVE-001: 选择同一 ID 的当前 sourcePath 并构建移动投影

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- 同一 ID 已同步的 sourcePath 移动应清理旧 pending 路径并暂存当前来源。

Proves:
- 真实 all 将所选旧路径 record.md 从 pending 移除，暂存 semantic-current.md 的新内容和新索引路径；未选 pending 保持。
