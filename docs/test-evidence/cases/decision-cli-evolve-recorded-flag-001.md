### Case DECISION-CLI-EVOLVE-RECORDED-FLAG-001: 已记录删除确认字段只随 discard 使用

Tests:
- `test:168490dc046315d5cbe90073bf01e375371c28ab8c18c9e6530b2b23458eaf85`
- `test:bc8314e5ddc921fb4b124382bdc880213b1643a201b69018e408b62c31088054`

Tags:
- `decision-records`

Contract:
- evolve 中 delete_recorded 的存在仅在同时指定 discard 时有效。

Proves:
- 原生 batch 拒绝带后继但无 discard 的 true 请求，退出 2 且未创建领域目录。
- 请求解码单元分别拒绝显式 false 与 true，不能把 false 当作缺席。
