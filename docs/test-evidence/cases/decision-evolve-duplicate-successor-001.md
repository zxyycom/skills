### Case DECISION-EVOLVE-DUPLICATE-SUCCESSOR-001: Evolve 拒绝重复后继

Tests:
- `test:168490dc046315d5cbe90073bf01e375371c28ab8c18c9e6530b2b23458eaf85`

Tags:
- `decision-records`

Contract:
- 一次 evolve 请求不能重复同一个后继 selector。

Proves:
- 真实 batch 请求在 successors 中用两种 alignment 重复同一 selector 时退出 2 并保持领域目录未创建；不覆盖不同别名解析得到同一身份。
