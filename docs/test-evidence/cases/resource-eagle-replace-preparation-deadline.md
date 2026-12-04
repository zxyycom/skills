### Case RESOURCE-EAGLE-REPLACE-PREPARATION-DEADLINE-001: 查询超过准备期限后拒绝替换

Tests:
- `test:080ecfe40d74027384137ba358995644dc725ffc6288207d7f2474ea89daa4c0`

Tags:
- `resource-records`

Contract:
- 替换准备超过期限后不能调用 `replaceFile()`，即使底层查询随后返回。

Proves:
- 在本机回环请求到达合成 SDK 查询后推进模拟单调时钟，再使查询返回。服务在回环应答中报告 500 `not_invoked` 及 `lookup` 阶段的 `PREPARATION_TIMEOUT`。用例覆盖查询返回时的期限检查。
