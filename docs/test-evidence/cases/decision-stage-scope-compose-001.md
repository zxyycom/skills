### Case DECISION-STAGE-SCOPE-COMPOSE-001: index 与 domain 顺序组合索引和正文快照

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- index 与 domain 分别暂存所选索引投影和正文，domain 保留先前 pending 索引。

Proves:
- 一个真实 CLI 工作流按 index→domain 暂存所选记录，最终正文采用当前字节、前一步的索引不变，未选记录不进入 pending。
