### Case DECISION-LIST-FACETS-001: Decision facets 使用完整投影并按 UTC 聚合

Tests:
- `test:3a8f181056379a0d49a233c10cfa6f259afd99df10a3ce53a935ec5af57cc27e`
- `test:8fc38b0078d1ddfea1f7f8b68c272611f888965e27c46498c028dd1fe1023fad`

Tags:
- `decision-records`

Contract:
- Decision 列表过滤不缩小 facets 统计范围；共享 facets 按 UTC 月和每记录唯一 tag 聚合。

Proves:
- 真实决策索引投影对活动过滤只返回活动记录，facets 仍含两条记录并计入归档记录。
- 共享聚合单元验证跨月时区换算成 UTC 时间和月份、同记录相同 tag 只计一次，并拒绝非法时间。
