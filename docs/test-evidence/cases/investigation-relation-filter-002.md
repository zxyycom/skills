### Case INVESTIGATION-RELATION-FILTER-002: 调查正文搜索保留独立的直接关系证据

Tests:
- `test:73479222dafc8d884fbf44a2eea98268613686098becebbb29e1c7228d8e876c`

Tags:
- `investigation-report`

Contract:
- 选定关系的发布快照证据应与调查正文搜索命中分别报告。

Proves:
- 真实 `investigation-report show` 按 `--related-to b` 与正文词 `needle` 查询，返回报告 `260101-a`，同时给出正文预览 `needle in body` 与不同来源的关系摘要 `edge detail`。
