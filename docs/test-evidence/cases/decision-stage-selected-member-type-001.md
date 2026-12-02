### Case DECISION-STAGE-SELECTED-MEMBER-TYPE-001: Stage 拒绝指向决策根外的选择 symlink 且不写入 pending

Tests:
- `test:7f450de54f7eb32398ad70206830a60d65f95e185d1b06d8f1499a56be8f0d9f`

Tags:
- `decision-records`

Contract:
- stage 所选来源必须是安全的非 symlink 文件。

Proves:
- Unix 实际文件系统采集拒绝所选路径指向根外的符号链接，外部文件字节保留；未启动 Git 或产生 pending 写入。
