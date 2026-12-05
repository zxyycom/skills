### Case TEST-EVIDENCE-PROJECT-SCAN-SCOPE-001: 项目注册扫描包含 MTS 与被 suppression 标记的 TypeScript

Tests:
- `test:fc0e2596abc48caac0bfad290f66fac107d6858a09fdc3c8f174424483988682`

Tags:
- `repository-tooling`

Contract:
- 项目注册采集发现 TypeScript 与 MTS 闭包中的测试；suppression 注释不能删去合法注册声明。

Proves:
- 同一入口导入 MTS 与带 `/* ast-grep-ignore */` 块注释的 TSX 测试。实际扫描得到两个测试声明，各自归于原始源文件。
