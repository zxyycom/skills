### Case GATE-MARKDOWN-PROOF-ACQUISITION-001: Markdown 内容证明跟踪磁盘选集及其内容

Tests:
- `test:7c98b123fbab6ab2bd71ac48433926ec238b6a8d093ea8438e0eeaf94f3b4faa`

Tags:
- `repository-tooling`

Contract:
- Markdown lint 的输入包括在维护范围内、被 Git 忽略且扩展名大小写混合的文档。

Proves:
- `git check-ignore` 确认嵌套的 `.mArKdOwN` 文件被忽略。新增该文件、同长度编辑、改名为 `.txt` 使其退出选集，三步均使计划因输入变化选择 lint。
