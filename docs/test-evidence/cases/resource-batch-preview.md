### Case RESOURCE-BATCH-PREVIEW-001: 静态预检不需要库

Tests:
- `test:4cc95cf6ba8528b4ed7de855d2dbdf57fc0795e56dfa4051d456937bf069a0b7`
- `test:c3a5dbc8ca8c83c522fc5f7ff55818329bedc5113d76e0b20786c58f80143825`

Tags:
- `resource-records`

Contract:
- 静态预检验证 YAML 与本地输入摘要，请求文件上限为 1 MiB，把库状态与授权留作未检查，不执行写入。

Proves:
- 领域入口检查原件的预期 SHA-256 和未查库项；真实 CLI 接受恰好 1 MiB 的合法 YAML，返回静态通过及未检查的库身份。只增加一个注释字节即以非零退出并保留 `request exceeds 1 MiB` 诊断；两次均未创建目标，保留请求字节。
