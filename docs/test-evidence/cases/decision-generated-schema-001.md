### Case DECISION-GENERATED-SCHEMA-001: 决策索引 Schema 验收 name 与 alignment

Tests:
- `test:6fbc0939c89a2005c740acbe31c2db39e4f471d16564f534b9a22553d468b2de`

Tags:
- `decision-records`

Contract:
- 决策索引 Schema 要求非空 name 与明确 alignment，并接受 active/aligned 和 archived/unaligned。

Proves:
- AJV 直接校验决策索引 Schema：接受 `active/aligned` 与 `archived/unaligned`，分别拒绝缺失或 `null` 的 `alignment`、缺失或空字符串的 `name`。
