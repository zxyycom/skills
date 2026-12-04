### Case NATIVE-RECORD-GIT-PUBLISH-001: Git 选择性发布按显式路径更新并保护未选内容

Tests:
- `test:1bcc2a10c425517b3f4f3d1ea900aad0a6c54003fd2a9ca5175d874b1ccdec5b`
- `test:a9d73fb29bb7c4b904ab0b242c484c6af02ac134d48a452e874a6c0614db0702`

Tags:
- `record-rust`

Contract:
- 选择性暂存遇祖先与子路径冲突时，须显式删除冲突项，并保留未选 pending 和工作树。禁用 `core.filemode` 时按 pending 的普通文件模式处理。

Proves:
- 真实 Git 中只暂存祖先路径时拒绝，index 字节不变；同批显式删除冲突子路径后，祖先的新内容进入 pending，未选 blob 和工作树中的子文件字节不变。
- 直接调用文件模式选择：禁用 `core.filemode` 时沿用 pending 的普通文件模式，并拒绝 pending 的符号链接模式。
