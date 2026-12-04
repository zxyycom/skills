### Case RESOURCE-EAGLE-HTTP-INPUT-GUARDS-001: CLI 拒绝未经授权或输入无效的替换

Tests:
- `test:a9a37bc6fb80737c6235c527256e4501c969a9f169c52dad4d3be3f978c48786`
- `test:b1908b5881952810e59cd68b6d0563b7c29bb3b48c48f36e7596c670dad267df`

Tags:
- `resource-records`

Contract:
- 替换只能在稳定的读写会话下发送；条目 ID、可选旧摘要和库外绝对源路径必需有效。

Proves:
- 只读会话不连接。服务已完成身份握手但发送前撤销时，对端在握手后只收到 EOF。两者均分类为未调用。
- 无效条目、畸形摘要、相对源、库内源及序列化后超过 64 KiB 的控制 JSON 都在读取会话前被拒绝；超大路径只在内存中构造，不创建文件。
