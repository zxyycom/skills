### Case TEST-EVIDENCE-PROJECT-REGISTRATION-GUARD-001: 注册扫描拒绝被 suppression 标记的嵌套测试

Tests:
- `test:5b5f13f9b86d88cae2da11f114c89022eaf8651e98fd785ec9c9004af5c06c5e`

Tags:
- `repository-tooling`

Contract:
- 项目不支持嵌套的测试声明，ast-grep suppression 注释不能绕过形状检查。

Proves:
- 实际扫描发现带 `ast-grep-ignore` 注释的嵌套 `test` 调用并以 `unsupported registration shape` 拒绝。
