### Case RECORD-SELECTED-LOCAL-CURRENTNESS-001: 局部同步保留未选发布修订

Tests:
- `test:3d7ed27a8dbc8f22a7661346022083a7e8daf0af93519861725cbe452f4fd98c`

Tags:
- `decision-records`

Contract:
- 决策选定同步可刷新所选来源，但不得把未选编辑一并发布。

Proves:
- 提交 A 的实际源改动后，已另行编辑的 B 在已发布索引中仍使用之前的 source revision。
