### Case RESOURCE-BATCH-PREVIEW-001: 静态预检不需要库

Tests:
- `test:4cc95cf6ba8528b4ed7de855d2dbdf57fc0795e56dfa4051d456937bf069a0b7`
- `test:c3a5dbc8ca8c83c522fc5f7ff55818329bedc5113d76e0b20786c58f80143825`

Tags:
- `resource-records`

Contract:
- 静态预检验证 YAML 与本地输入摘要，把库状态与授权留作未检查，不执行写入。

Proves:
- 领域入口检查真实原件的预期 SHA-256 和未查库项；真实 CLI 在不存在的目标上纯预检成功，带恢复选项但无 --apply 的调用为参数错误。两次都不改请求，不创建库或恢复目录。
