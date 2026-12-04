### Case GATE-MARKDOWN-LINT-001: Markdown lint 按维护范围阻断文档问题

Tests:
- `test:96c51d4fbbe23e2ad4d31159ed7301e118f08f6fe11ae56b64feff3bdafef306`

Tags:
- `repository-tooling`

Contract:
- 项目 Markdown lint 阻断维护文档的问题；历史资源、candidate、upstream 与参考原文不进入维护范围。

Proves:
- 排除路径中的坏链接不影响有效 `maintained.MARKDOWN` 的通过。
- 维护范围内同一文件改成空链接后 Check failed，报告 sourceFileCount 为 1。
