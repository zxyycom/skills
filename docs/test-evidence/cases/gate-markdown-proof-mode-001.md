### Case GATE-MARKDOWN-PROOF-MODE-001: Markdown 内容证明的权限身份

Tests:
- `test:c0cc96b6f0420546d82c61624cb1230a81e2341502eb32f5c2ceff2543f6fb8e`

Tags:
- `repository-tooling`

Contract:
- 在 POSIX 上，Markdown 内容证明同时取决于源文件字节与权限模式。

Proves:
- 根 Markdown 文件的权限从 `0600` 改为 `0644`，字节不变，计划仍选择 lint。此项在 Windows 跳过。
