### Case GATE-MARKDOWN-PROOF-EXCLUSIONS-001: Markdown 内容证明的原生排除

Tests:
- `test:5bba4c7a3b80169186e8b9ea6cc229c056f5b630fa0556ba83f605e05531775c`

Tags:
- `repository-tooling`

Contract:
- 内容证明使用与原生检查一致的当前源排除，且不得以文档排除裁掉公共配置闭包。

Proves:
- 只修改被排除的历史报告资源时计划复用 lint；修改 Gate 的原生检查配置实现时计划选择 lint。
