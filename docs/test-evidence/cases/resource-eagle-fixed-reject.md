### Case RESOURCE-EAGLE-FIXED-REJECT-001: 固定索引替换拒绝与批次结果

Tests:
- `test:1bf302b9bdb7901fb0b619c94c1e56540167051622e7217b59eb7651f7c9bd1a`
- `test:c4dbd01c2428d0caee185e8dc0128b8489b96e608c1cc8b74c3fc1ef1e6243e4`

Tags:
- `resource-records`

Contract:
- 只有明确失败且同 ID 仍可读到已验证旧字节，才报告未生效；证据不足报告未知。

Proves:
- transport 夹具对照确定拒绝、未确认和拒绝后损坏，检查错误分类及未损坏情形的旧摘要；批次夹具对确定拒绝观察未生效和后项未执行，原索引字节未变。不证明真实 Eagle 的替换失败语义。
