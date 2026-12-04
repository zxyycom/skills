### Case NATIVE-RECORD-DECISION-FLOW-001: 发布决策只修改 flow YAML 的指定字段

Tests:
- `test:dc419f004fb22b9e4c54b3b49be6077faad986b5744b1c8442f4c4b73bfb9cfc`

Tags:
- `record-rust`

Contract:
- 决策发布应保留 flow YAML 未选字节，索引指纹应按实际写出正文计算。

Proves:
- 私有发布事务的正文逐字节等于原文仅替换 `status`、`alignment`、`createdAt` 的结果，保留 BOM、CRLF 和其余成员；索引的来源指纹等于实际输出指纹。
