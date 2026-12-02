### Case NATIVE-RECORD-GIT-PUBLISH-001: 真实 Git 选择性发布

Tests:
- `test:070c4c57fc1d97c7a5afe568cbb1e25d3326249bcae89568eb71c895a0358a59`
- `test:1bcc2a10c425517b3f4f3d1ea900aad0a6c54003fd2a9ca5175d874b1ccdec5b`

Tags:
- `record-rust`

Contract:
- Git 暂存须保留未选 pending 与工作树，并处理所选变更。

Proves:
- 真实 Git 验证选中新增、删除和模式／链接写入以及未选暂存保持；禁用 core.filemode 后按已观察 pending 选择普通文件模式由逻辑测试承接。
