### Case DECISION-STAGE-BOOTSTRAP-MISSING-001: 无索引投影时 Domain 选择拒绝无 locator 的 ID

Tests:
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `decision-records`

Contract:
- Decision domain 选择在没有任何索引投影时，不得接受无法从 pending 路径定位的 ID。

Proves:
- 调用 Decision domain 选择器，HEAD、工作区和 pending 的索引投影均缺失；标准 pending 路径对应的 ID 可解析，无法定位的 ID 返回 `SelectorUnresolved`。
