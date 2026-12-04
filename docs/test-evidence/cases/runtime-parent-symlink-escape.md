### Case RUNTIME-PARENT-SYMLINK-ESCAPE-001: 源码采集与构建拒绝父目录链接逃逸

Tests:
- `test:2bf1977bfc5d83e9b71849c962c59ed340929670157bc03d8244111dded6b042`

Tags:
- `repository-tooling`

Contract:
- 采集源码和使用已有采集结果构建时，源码路径都须解析到工作区可信的 `tools` 目录内。

Proves:
- 先采集有效源码，再把其父目录换成指向工作区外的链接。重新采集和使用旧结果构建都报告路径越界；未生成 `skills` 目录，外部标记文件内容保持不变。
