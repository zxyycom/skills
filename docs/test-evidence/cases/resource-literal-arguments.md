### Case RESOURCE-LITERAL-ARGUMENTS-001: 资源字面搜索跨行但须显式开启正文

Tests:
- `test:160a11950dfc5bd5f4f262296db7dfdd2564e787502b6e386019ba2abdce3f03`

Tags:
- `resource-records`

Contract:
- 仅出现在 Markdown 正文中的字面文本不应被默认元数据查询误命中。

Proves:
- 真实 CLI 中跨行文本默认不命中，显式 `--body` 后返回具体正文匹配及覆盖状态。
