### Case TEST-EVIDENCE-PROJECT-SOURCE-PROBES-001: 快照指纹只接纳完整的探测结果

Tests:
- `test:89415b0426e26795f8fd531e2f6f74a23c1cbd4fab11c69435a7d3e5f102db2d`

Tags:
- `repository-tooling`

Contract:
- 来源指纹只接纳完整的 Git 目录枚举结果。

Proves:
- 模拟 Git 退出 0 且输出有效路径，但同时报告目录无法读取，指纹计算以枚举错误结束。
