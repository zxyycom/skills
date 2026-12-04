### Case NATIVE-RECORD-DECISION-PENDING-001: 决策改名保护领域目录 pending

Tests:
- `test:124190f5575c7b94adda23d009430cd65bcd96b59142f05406a4bfe20dd5f20c`

Tags:
- `record-rust`

Contract:
- 决策改名须拒绝领域目录中已存在的 pending，不覆盖源或暂存索引。

Proves:
- 私有 Git 仓库有 HEAD 且领域目录有 pending 时，事务不提交且报告 `decision-records.rename-pending-stage-conflict`；Git index 与原来源字节不变，不创建目标路径。
