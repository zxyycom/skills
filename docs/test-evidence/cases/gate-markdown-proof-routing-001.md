### Case GATE-MARKDOWN-PROOF-ROUTING-001: Markdown 内容证明的路由

Tests:
- `test:eca9192ebe1480ac5b88b3da0d2a034c0a40301cb69909a7c6025d0a9dd4f293`

Tags:
- `repository-tooling`

Contract:
- 稳定 Markdown 与规则输入可复用内容检查，不因无关业务 TypeScript 字节变化执行。

Proves:
- 修改普通业务 TypeScript 不影响已发布的 lint 证明；修改 Markdown 正文则激活 `markdown-content` 并使计划选择 lint。
