### Case INVESTIGATION-RENAME-PATH-001: 正式报告改名计划选择不冲突的路径

Tests:
- `test:48c73cfdda737660d9c70450ee786bd5dd4a562f08bd599ca18b3704a722dde3`

Tags:
- `investigation-report`

Contract:
- 正式报告目标名路径占用时，rename 计划选择完整 ID basename；两个候选路径都占用则拒绝。

Proves:
- 共享 `plan_rename` 的 `InvestigationFormal` 单元在 `new.md` 占用时返回 `261106-new.md`，两路径都占用时返回 `PathConflict`。
