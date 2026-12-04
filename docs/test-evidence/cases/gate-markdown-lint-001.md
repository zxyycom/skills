### Case GATE-MARKDOWN-LINT-001: Markdown lint 按维护范围阻断文档问题

Tests:
- `test:96c51d4fbbe23e2ad4d31159ed7301e118f08f6fe11ae56b64feff3bdafef306`

Tags:
- `repository-tooling`

Contract:
- 项目 Markdown lint 阻断维护文档的问题；历史资源、candidate、upstream 与参考原文不进入维护范围。

Proves:
- 有效的 `maintained.MARKDOWN` 通过检查，即使排除路径中的文档含有空链接。
- 将同一维护文件改成空链接后，检查失败，报告 `sourceFileCount` 为 1。
