### Case IR-RESOURCE-SAMPLE-REUSE-001: 压缩采样复用可覆盖窗口的文件头

Tests:
- `test:c807b607845380a10c245324ef44829d87936a11f8b5915622e77dffb56b254c`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 采样读取应复用已读头部，避免重复消耗预算。

Proves:
- 请求四个 8192 字节窗口的 10000 字节文本在 10000 字节预算内完成，预留读取量及压缩输入均为 10000 字节。
