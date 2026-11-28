### Case RESOURCE-BATCH-CONFIRM-REGISTRATION-001: 显式确认已生效登记但不补写回执

Tests:
- `test:0708bd0fd80fc9f02f71fa2902f3dc7455445241c66c282a4c7da037cdc63582`
- `test:fa2238232a3e209ee290bfdbefdad56c023c8137b00c3b708ecd2ed7b2c3e282`

Tags:
- `resource-records`

Contract:
- 仅在独立回读确切库、索引与原件后确认；只追加本机记录，历史缺回执仍是未知，不重导、不写库或继续执行后项。确认只开放显式另提交的未执行后缀。

Proves:
- 领域测试用真实 pending 检查预览不写、追加记录及完整批次或已确认项禁止重放；实际 Eagle 适配器在指针已发布但丢回执时产生日志，源文件移除后仍能回读。改变当前原件后确认拒绝且日志不变；恢复后仅追加一行，旧字节、库修订和写次数不变。
