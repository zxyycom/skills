### Case DECISION-STAGE-INPUT-001: Stage 拒绝重复与路径形选择器

Tests:
- `test:3d1eb940b1f635dd6b04d7f383cc0d9e2dc5829353ea785722f2587c9baa49d0`

Tags:
- `decision-records`

Contract:
- stage 拒绝重复和路径形选择器。

Proves:
- 真实 CLI 在未初始化的工作区拒绝非法 scope 和重复 selector，退出状态为 2，目录保持为空。
