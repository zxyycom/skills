### Case GATE-DEFINITION-CATALOG-001: quick 保留完整检查目录并启用固定基线

Tests:
- `test:920b23dd5536416e9499cd599fbab2aed384d7de3ec2e7cc7adfcd8e04cbcc65`

Tags:
- `repository-tooling`

Contract:
- `quick` 改变检查的启用条件，保留完整检查目录、依赖和资源声明。

Proves:
- 配置中的环境、密钥检测、JSON、JSON Schema、Markdown 链接和 Markdown lint 六项无需额外标志即可启用；类型检查等基线外样例带有范围限制。与增量定义逐项对照，检查 ID、依赖和资源声明均保留。
