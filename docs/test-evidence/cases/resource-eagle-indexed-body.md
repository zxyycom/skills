### Case RESOURCE-EAGLE-INDEXED-BODY-001: Eagle 正文命中来自当前固定索引

Tests:
- `test:b17452ffb9a1d1e57a36ab9ba77bb655e61c74ff7a2025398ff6932b245268bb`

Tags:
- `resource-records`

Contract:
- Eagle 候选查询默认查已校验的索引正文，可同时归因正文和结构字段，不逐条请求原件；`--body` 不扩大范围。

Proves:
- 读取固定索引后，集合与资源都能仅由中文正文命中；加 `--body` 的机器结果相同。
- 重叠关键词同时归因为 `body`、`tags`、`title`；独立的原件名线索只归为 `filename`，原件不可用也不影响查询，条目请求仅指向固定索引。
