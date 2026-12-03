### Case RESOURCE-EAGLE-PUBLISHED-DISPLAY-WIRE-001: 原生展示写协议保留完整文本和缺省字段

Tests:
- `test:b3845eace57303a961b8d76aa3d0d9801540c10cc27175660525d8ff3bc27c76`

Tags:
- `resource-records`

Contract:
- 原生 v2 元数据请求只提交允许且明确提供的字段，区分字段缺省与清空。

Proves:
- 实际 Rust 请求构造器的 JSON 往返解码，保留包含非 BMP 字符、CRLF、分隔线及末尾换行的注释，以及名称、标签和清空值；仅验证客户端序列化，不推定服务端容量。
- 未提交字段及文件夹、评分不出现在 JSON，空操作和类型错误在发送前拒绝。
