### Case RESOURCE-SUCCESSOR-INVALID-INDEX-001: 矛盾的版本身份不能投影为可用历史

Tests:
- `test:316940892dfea4e0ba73e3b5bb61b8e268fe08b783112d149915ddd0f8d2e0b2`

Tags:
- `resource-records`

Contract:
- 版本快照、来源绑定、沿革和当前版须相互一致。

Proves:
- 单独破坏原件端点或登记键、跨沿革前序、前序环、当前版与快照字段，逐项断言投影拒绝并指出相应错误。
