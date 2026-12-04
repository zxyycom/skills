### Case DECISION-NATIVE-BUILD-RELATIONS-001: 决策组合图拒绝悬空目标和未归档前序

Tests:
- `test:1485e8f104936cefa55fddb1d0195c5dbcf2ed9c459492faae1e00eb3625f767`
- `test:d0e8607153957bc765119ffa5bbdf0deed94952e55c77dc41bd158408293c76f`

Tags:
- `decision-records`

Contract:
- 决策关系进入完整投影后仍须通过目标存在性及修订前序状态校验。

Proves:
- 选定同步的组合投影拒绝不存在的目标。
- 独立索引图接纳指向归档前序的修订边；仅将此前序改为活动状态后拒绝该图。
