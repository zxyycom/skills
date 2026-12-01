### Case RESOURCE-SUCCESSOR-EXACT-CORRECTION-001: 只订正同一 ID 下点名的历史版

Tests:
- `test:601763fa2f2398437ccb0ab2c55463841f9a7ad1b74f4c21692cb5ebfd05b71c`

Tags:
- `resource-records`

Contract:
- 元数据订正针对确切版的旧值；不能生成新版本、改变当前版或改写相邻快照。

Proves:
- 同 ID 下 V2 已当前时，以 V1 的旧标题成功订正 V1；两版数量、整份 V2、当前指针和默认标题保持原值；继续使用旧的 V1 预期值被拒绝。
