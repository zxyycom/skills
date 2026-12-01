### Case RESOURCE-SUCCESSOR-ORIGIN-IDENTITY-001: 同一份已登记原件只能有一个出处

Tests:
- `test:a0469c179f47ac6fce5b8923b2195901531d45e2ceeda1f60bd0727791535e6a`

Tags:
- `resource-records`

Contract:
- 复用的已登记原件不可自称第二个起点；相同内容摘要本身不等于复用同一原件。

Proves:
- 让后继的同一原件改称自身为来源，错误含两个端点；给它独立的条目及登记键后，同摘要仍可正常投影。
