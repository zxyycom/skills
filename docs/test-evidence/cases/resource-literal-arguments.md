### Case RESOURCE-LITERAL-ARGUMENTS-001: 真实参数与字面搜索

Tests:
- `test:0e7f976a83fad6bd8709200f637aed567ae45241af8f565ce38fc69edde6635f`
- `test:160a11950dfc5bd5f4f262296db7dfdd2564e787502b6e386019ba2abdce3f03`
- `test:c0f9f991f4110d6b1c0f777cadec7fa8b189f97632a2bd6e283f98465256499b`

Tags:
- `resource-records`

Contract:
- 合法前导连字符身份可查询；帮助标记可作为检索文本，Markdown 正文按字面匹配且须显式开启。

Proves:
- 真实 argv 使用 `--` 传递前导连字符 ID，以 `--query=--help` 传递字面搜索词。
- 仅在正文出现的跨行文本不命中默认查询；显式 `--body` 命中并归因正文、区分 coverage。
