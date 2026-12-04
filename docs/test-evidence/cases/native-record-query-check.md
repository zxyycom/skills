### Case NATIVE-RECORD-QUERY-CHECK-001: 调查检查与同步的正式来源验收

Tests:
- `test:45bcc3e6a72baeb54b20a069f8ed5b66bac8984524604a227343fae706f8a1b1`
- `test:52817990ef0b700510f24d1f8eccf6ebf7c260f33c32f29dd5f33c940b664370`

Tags:
- `record-rust`

Contract:
- 调查检查应返回所有已采集的独立错误，不把未检查索引的结果标为完整成功。
- 正式同步不接纳带 BOM 的来源，不得据此创建索引或改写来源。

Proves:
- 真实调查 CLI 对两份无效来源返回失败和两条诊断，`scope` 为 `partial`，`indexChecked` 为 false。
- 真实调查 `sync-index` 对带 BOM 的来源失败，来源字节保持且未创建索引；仅去掉 BOM 后，同一来源可成功同步并创建索引。
