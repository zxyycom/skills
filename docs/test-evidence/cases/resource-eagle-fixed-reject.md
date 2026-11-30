### Case RESOURCE-EAGLE-FIXED-REJECT-001: 固定索引替换拒绝与批次结果

Tests:
- `test:c4dbd01c2428d0caee185e8dc0128b8489b96e608c1cc8b74c3fc1ef1e6243e4`

Tags:
- `resource-records`

Contract:
- 只有明确失败且同 ID 仍可读到已验证旧字节，才报告未生效；证据不足报告未知。

Proves:
- 批次经 transport 夹具对照确切拒绝、未确认和拒绝后损坏：三种均停止后项；确定拒绝且原索引字节未变时报告未生效，其余报告未知。不证明真实 Eagle 的替换失败语义。
