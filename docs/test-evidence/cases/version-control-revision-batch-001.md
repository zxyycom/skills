### Case VERSION-CONTROL-REVISION-BATCH-001: 批量读取受范围约束的 revision 快照

Tests:
- `test:f6885c9b7f89b13009524653c36b3cac544bf6eef36a4fbf8550644d3ad803e5`

Tags:
- `version-control`

Contract:
- `readRevisionFiles` 按字面仓库相对路径范围读取整个或选定 revision 快照；路径中的 Git pathspec 元字符不扩展，并以规范路径稳定排序返回文件字节与文件表示。

Proves:
- 全 revision 读取保留普通文件、可执行文件和符号链接 blob 的字节、文件表示与排序。
- 单路径、多路径、重叠范围和无匹配范围分别返回精确、去重或空的结果。按字面查询 `docs/[ab].md` 时只返回该文件，不返回按通配语义会命中的 `docs/a.md`。
