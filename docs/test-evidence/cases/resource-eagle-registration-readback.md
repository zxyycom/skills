### Case RESOURCE-EAGLE-REGISTRATION-READBACK-001: 登记按对象 ID 回读

Tests:
- `test:ef815f931dfef39987ddbb372994b18fa0658d338d4046c53f96b5083ac8ef32`

Tags:
- `resource-records`

Contract:
- 日常登记回读确切登记对象，不遍历无关备注；丢发布回执仍以可证明的现状为准。

Proves:
- 固定索引夹具模拟保存后丢发布回执，且库内有带坏备注的无关对象。批次应用、后项标签生效；回执对象 ID 和摘要与索引及原件一致。操作探针见到按回执对象 ID 的查询，所有查询只限固定索引 ID、回执对象 ID 或该对象的精确登记键标签，没有宽查无关备注。
