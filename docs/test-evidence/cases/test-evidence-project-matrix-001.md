### Case TEST-EVIDENCE-PROJECT-MATRIX-001: 注册扫描展开有限字面量矩阵的动态名称

Tests:
- `test:1eedf5a9f7a938a6f501c66864be9948d6ef49c1e717f80dd13dbf4e6547ccd7`

Tags:
- `repository-tooling`

Contract:
- 有限字面量 for-of 矩阵中的单个模板插值名称必须映射到静态源声明。

Proves:
- 真实 AST 扫描的捕获展开为 `matrix red` 和 `matrix blue`，二者都归于矩阵声明所在文件。
