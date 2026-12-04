### Case RESOURCE-EAGLE-NATIVE-ADD-NOT-SENT-001: 明确未发送的 Add 可用同键重试

Tests:
- `test:1e20038477d29e7145770f108dd47ca819cce89f3f109331f3aaf72b7306c034`

Tags:
- `resource-records`

Contract:
- 已能判明 Add 请求未发送且回执已安全复位时，不报告导入未知，也不阻止调用方按原授权重试同一登记键。

Proves:
- 原生 Add 替身首次在创建条目前报告未发送。批次返回 `not-applied`，主索引原字节不变。使用同一登记请求重试可以落盘，回执引用替身中唯一新增的条目。
