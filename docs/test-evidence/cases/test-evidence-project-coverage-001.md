### Case TEST-EVIDENCE-PROJECT-COVERAGE-001: 项目检查拒绝未被 Case 覆盖的注册测试

Tests:
- `test:f01a5121eb2729044f8dff08245c0363275756dc6ca2d463951b6f6a58c9f1a9`

Tags:
- `repository-tooling`

Contract:
- 项目 wrapper 必须要求每个注册实体都有有效 Case，并在覆盖完整时成功；Case 变化后重新判断覆盖。

Proves:
- 首次验收真实注册的本机实体和声明的外平台引用。随后只改 Case 与索引：加入未知引用得到 `project.references-references-invalid`，去掉本机实体的引用得到 `project.entity-without-case`；两次检查都没有重新注册测试。
