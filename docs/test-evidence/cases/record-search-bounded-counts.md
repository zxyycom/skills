### Case RECORD-SEARCH-COUNTS-001: 首个隐藏命中的早停与末文件精确计数

Tests:
- `test:240bb720033ffe3ca825886da9faf5c2fbfa402bc9081312c1ddd74e6150c5ca`
- `test:2ade2e55bf96f4b34a0a6d177f353a0cfa338dae9d36e4e8e4fe6610e1b14f2a`

Tags:
- `record-search`

Contract:
- 返回预算满后在首个隐藏命中处停止并计数；存在未扫描文件为 lower-bound，最后文件为 exact。

Proves:
- 调查原生内容搜索只返回一份报告。两份已索引报告读完时，包含未返回项在内的精确计数为 2，结果受限而预览完整；追加第三条未扫描的索引条目后，计数 2 标为下界，`scanComplete: false`。
- 直接调用共享文件搜索，确认还有未扫描文件时，首个未返回的命中也计入下界。
