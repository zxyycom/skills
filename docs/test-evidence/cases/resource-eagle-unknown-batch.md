### Case RESOURCE-EAGLE-UNKNOWN-BATCH-001: 未知登记不锁住无关请求

Tests:
- `test:b1cf30360ffd64315b11aa3a53aabf9bdc2de926ee3797c4713fde5feed4aac5`

Tags:
- `resource-records`

Contract:
- 不确定登记停止原批，不自动重放；后续无关请求不依赖旧恢复日志。

Proves:
- 模拟导入回执丢失，首项未知且尾项未执行；新适配器提交不同引用成功，旧引用未进入索引，夹具只含一次旧导入与一次新导入，旧日志字节不变。
