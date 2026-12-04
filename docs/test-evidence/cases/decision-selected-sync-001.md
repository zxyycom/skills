### Case DECISION-SELECTED-SYNC-001: 所选决策同步核验必要依赖并保留未选修订

Tests:
- `test:1485e8f104936cefa55fddb1d0195c5dbcf2ed9c459492faae1e00eb3625f767`
- `test:3d7ed27a8dbc8f22a7661346022083a7e8daf0af93519861725cbe452f4fd98c`
- `test:6d193a90976e6fe87d936d5458d1ea927782e5623ab6d5aeb23fc142ad944541`

Tags:
- `decision-records`

Contract:
- 选定同步只接纳所选变化，必要依赖须仍匹配已发布事实，最终组合不得产生悬空关系。

Proves:
- 真实文件中的必要依赖漂移让预检返回 `dependency-stale`，恢复后覆盖所选项及依赖；另一事务更新所选来源而保留已编辑的未选来源的旧修订。
- 组合投影拒绝指向不存在目标的所选条目。
