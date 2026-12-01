### Case RESOURCE-EXACT-REFERENCE-REUSE-001: 查询引用原样传给取件和 YAML

Tests:
- `test:9113369f38a778f5ed0709d583693b69a6e05b9e0b220251ad4c43c59f31b3be`

Tags:
- `resource-records`

Contract:
- 整版和确切成员在查询输出中可区分；接受对应粒度的取件与 YAML 字段可直接消费。

Proves:
- 真实 Markdown CLI 输出整版、主文件和另一成员；取另一成员得到合成原件字节，原样填入关系和图包目标通过静态预检。不证明 YAML 已应用。
