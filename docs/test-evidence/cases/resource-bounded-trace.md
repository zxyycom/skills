### Case RESOURCE-BOUNDED-TRACE-001: 有界溯源使用同一修订

Tests:
- `test:89077364df6f773b84ba5408281320cbc8adf9fb96b8c8b175c3a721f4894619`

Tags:
- `resource-records`

Contract:
- 追溯输出真实方向、确切边和截断，深度或边数约束不改变所读修订。

Proves:
- 真实 CLI 从原件端显式展开该版成员，检查版本父边及成员下游边；从图包别名端检查唯一上游成员边。降低边数上限报告截断，全部使用同一修订。
