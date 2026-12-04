### Case DECISION-RENAME-PENDING-001: Decision rename 拒绝领域目录已有 pending

Tests:
- `test:124190f5575c7b94adda23d009430cd65bcd96b59142f05406a4bfe20dd5f20c`

Tags:
- `decision-records`

Contract:
- Decision rename 不应越过领域目录已有的 pending。

Proves:
- 私有 Git 仓库有 HEAD 且领域目录有 pending 时，事务不提交且报告 `decision-records.rename-pending-stage-conflict`；Git index 与原来源字节不变，不创建目标路径。
