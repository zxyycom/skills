### Case RESOURCE-EAGLE-COMPANION-BATCH-001: 固定索引后台服务的日常写入与无服务拒绝

Tests:
- `test:3799406f6acacf405ecda242e5236f8296250608e69e05a89a75c5f49eadb890`
- `test:f14822e23b903b3885a7de7d51b544e177da4f6e5b4ad63b3cd304599b616a58`

Tags:
- `resource-records`

Contract:
- 日常批次只有在固定条目的后台服务应答后才开始导入；成功以同 ID 的实际整文件摘要及索引内容为准。

Proves:
- Rust 经真实文件信箱与 Node 伴随服务连接到 Eagle 替身；唤醒后登记、改标签，两次都只替换固定 ID，原件只导入一次。替身 SDK 返回非布尔值，重开适配器按固定 ID 回读预期标签及整文件摘要。
- 同一固定索引无服务应答时，导入前超时；服务发现活动库不符或缺少可调用的替换方法时，在导入前拒绝。三种情况都不执行后续项，导入与 SDK 调用计数为零，索引字节不变。
