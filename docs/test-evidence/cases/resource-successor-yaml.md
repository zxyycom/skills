### Case RESOURCE-SUCCESSOR-YAML-001: 后继与确切订正区分公开操作和目标身份

Tests:
- `test:af03aff1222e86566c0c5256ac78d13ea170fd90a1952171b1d739bb675a06fc`

Tags:
- `resource-records`

Contract:
- 后继不能提供已分配的结果 ref，不默认切换当前版；确切订正使用整版而非成员身份。

Proves:
- 只提供基版的后继解析为不切换当前版且可没有源，附结果 ref 或使用内部 `successor` 动作名则拒绝；确切整版订正通过，同引用带成员时拒绝。
