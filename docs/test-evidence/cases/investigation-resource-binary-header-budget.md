### Case IR-RESOURCE-BINARY-HEADER-001: 非文本文件的副本仍需完整比较

Tests:
- `test:6a78b733c02fb4e9a32b0c2300b3d4b9a7b692a6c42d2b9eb7b427a176dcfcdd`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 相同头部不能确认不同路径是副本；需要比较的非文本资源不参与文本压缩观察。

Proves:
- 三个等长 PNG 中只有两份完整字节相同，第三份仅在头部之外不同；扫描只把前两份归一组，三份均标记完整字节比较且无压缩观察。
