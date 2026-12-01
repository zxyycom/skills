### Case DECISION-CLI-EVOLVE-SUCCESSOR-REQUIRED-001: Evolve 要求显式后继

Tests:
- `test:168490dc046315d5cbe90073bf01e375371c28ab8c18c9e6530b2b23458eaf85`

Tags:
- `decision-records`

Contract:
- evolve 请求必须给出非空 successors；discard 是追加操作，不能代替后继。

Proves:
- 真实原生 batch 对未传 successors 的请求及仅带 discard 的请求都退出 2 且不创建领域目录；本节点不覆盖空列表。
