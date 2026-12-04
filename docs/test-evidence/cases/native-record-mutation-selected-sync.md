### Case NATIVE-RECORD-MUTATION-SELECTED-SYNC-001: 两域选择性同步保留未选投影并验证变更边界

Tests:
- `test:1485e8f104936cefa55fddb1d0195c5dbcf2ed9c459492faae1e00eb3625f767`
- `test:3d7ed27a8dbc8f22a7661346022083a7e8daf0af93519861725cbe452f4fd98c`
- `test:6d193a90976e6fe87d936d5458d1ea927782e5623ab6d5aeb23fc142ad944541`
- `test:9cc4f6078b124a73140c58049165f937695be107b064645a0a0f3592543eb9bc`
- `test:b57fb8c86345ac03e9f0f5bd132527c69b17a5974afa552b5ed24e5d8866437f`

Tags:
- `record-rust`

Contract:
- 选定同步不能发布未选来源的改动；动作必须满足依赖当前性和领域投影约束。

Proves:
- 决策所选提交保留未选 revision；同路径改身份必须同选旧新 ID，相关范围只扩展实际事件，必要依赖漂移与组合悬空目标被拒绝。
- 调查所选提交保留未选状态和 revision，删除目标仍有旧资源 owner 时索引不变。
