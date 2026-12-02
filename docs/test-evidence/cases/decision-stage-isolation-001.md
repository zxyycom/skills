### Case DECISION-STAGE-ISOLATION-001: Stage 隔离未选择的文件系统变更

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- stage 刷新所选 scope，同时保留未选 pending。

Proves:
- 真实 all 批次保留未选 pending 正文与索引投影；独立 CLI 组合验证 index→domain 仍不纳入未选正文。
