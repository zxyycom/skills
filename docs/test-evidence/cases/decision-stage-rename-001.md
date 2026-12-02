### Case DECISION-STAGE-RENAME-001: Stage 以一个 ID 表达语义 sourcePath 改名

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- basename 是存储位置而非身份；同步后单选 ID 可暂存语义路径移动与正文编辑。

Proves:
- 同一所选 ID 改为 semantic-current.md 且标题变化后，all 暂存新正文字节和索引路径并清理旧 pending。
