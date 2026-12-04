### Case GATE-CATALOG-LEAF-OWNER-001: catalog 保留 leaf 身份而不消费无关 helper

Tests:
- `test:4b86c593833386ee6b3cd158474f3350ceb81dd3a459af715c8772a5da6d417c`

Tags:
- `repository-tooling`

Contract:
- catalog 的 leaf 从磁盘消失时不得复用旧证明；未读 helper 内容不扩大证明域。

Proves:
- 私有 Git 仓库内放入匹配 catalog 测试 leaf 路径规则的文件和同目录 helper。只修改 helper 字节时，计划判定 catalog 可复用；实际删除 leaf 文件后，计划判定 catalog 必须执行。测试不导入 fixture，也不运行 catalog。
