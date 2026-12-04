### Case NATIVE-RECORD-QUERY-SNAPSHOT-001: 决策列表、正文和重划追踪的快照投影

Tests:
- `test:3a8f181056379a0d49a233c10cfa6f259afd99df10a3ce53a935ec5af57cc27e`
- `test:3b88c658f2cf70da23bb880d6e971be8ecef2ddd924c243c13b2c2608233492c`
- `test:42eb5cff49a4ba8f6ba9d3c5507e1b0d673372b9bc79321b0f35067b43dacfef`
- `test:8fc38b0078d1ddfea1f7f8b68c272611f888965e27c46498c028dd1fe1023fad`

Tags:
- `record-rust`

Contract:
- 列表过滤不缩小统计快照；正文须核对身份；预算不足时不得只投影一部分重划事件。

Proves:
- 活动列表过滤仍在 facets 计入归档记录；共享 facets 单元验证 UTC 月份和单记录 tag 去重。
- Decision show 返回身份相符的当前原文及一条警告，身份不符时拒绝。重划 trace 在预算不足时保留根节点并报告完整的被阻断重划成员和所需预算。
