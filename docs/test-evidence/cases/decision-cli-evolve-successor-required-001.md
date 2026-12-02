### Case DECISION-CLI-EVOLVE-SUCCESSOR-REQUIRED-001: Evolve 要求显式后继

Tests:
- `test:168490dc046315d5cbe90073bf01e375371c28ab8c18c9e6530b2b23458eaf85`

Tags:
- `decision-records`

Contract:
- evolve 请求必须给出非空 successors；discard 是追加操作，不能代替后继。

Proves:
- 真实原生 batch 对缺少 successors、缺少 successors 但指定 discard、以及 successors 为空列表的请求都退出 2，返回指向后继条件的 invalid-request，不创建领域目录。
