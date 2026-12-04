### Case RESOURCE-QUERIES-CASE-001: 详情标记过期索引并不输出可信引用

Tests:
- `test:bc85c8932a805738e1917082bc8e9761e9b9c85f90bb1c0dc8ca47479982cc45`

Tags:
- `resource-records`

Contract:
- 已编辑源卡不应以过期索引给出可复用确切引用。

Proves:
- 生成索引后修改源卡正文，实际 `show` 返回 `freshness: stale`，不输出 `references`。
