### Case RESOURCE-EAGLE-WIRE-UNICODE-001: Eagle 传输保留 Unicode 源文件名

Tests:
- `test:ce5487dba510d0819979b117fcc5db5edf8baa473adeb5866bc929255b4af4b4`

Tags:
- `resource-records`

Contract:
- Eagle 请求的 JSON 通过 ASCII 转义表示源路径，解码后必须无损。

Proves:
- 含中文和非 BMP 字符的路径经真实请求编码变成 ASCII JSON，往返解析与原输入相同。
