### Case RESOURCE-EAGLE-REPLACE-PREPARATION-DEADLINE-001: 查询超过准备期限后拒绝替换

Tests:
- `test:080ecfe40d74027384137ba358995644dc725ffc6288207d7f2474ea89daa4c0`

Tags:
- `resource-records`

Contract:
- 替换准备超过期限后不能调用 `replaceFile()`，即使底层查询随后返回。

Proves:
- 本机回环请求到达合成 SDK 查询后，推进模拟单调时钟，再返回可替换条目。测试提供可供下一阶段使用的模拟文件准备结果，观察到服务在查询阶段回复 500 `not_invoked` 及 `PREPARATION_TIMEOUT`，合成 `replaceFile()` 调用次数为零。
