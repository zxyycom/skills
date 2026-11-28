### Case RESOURCE-EAGLE-WIRE-RECEIPT-001: Eagle 回执解码不吞掉截断

Tests:
- `test:13e2bc8973181bc96a99a8e58bf18f8479adbf1488b1ed73efa3d62299450969`
- `test:93e28cbb62f3d306bde0f1cdb40d49a304a4f6c1a119c7944a68179f8441d973`

Tags:
- `resource-records`

Contract:
- HTTP 成功状态不是完整工具回执；完整声明长度可以结算，无须继续等连接关闭。

Proves:
- 对照 close framing、长度声明大于可解析 JSON 的截断回执，以及发送完整声明帧但后续读取会阻塞的输入；分别验证正常完成、明确拒绝和无须等待 EOF。
