### Case TEST-EVIDENCE-PROJECT-SOURCE-PROBES-001: 来源指纹覆盖测试输入并拒绝不完整枚举

Tests:
- `test:0e5406749c599de832a81dd491bd72208d966f0cb7bd29e021d18f5a80810db0`
- `test:89415b0426e26795f8fd531e2f6f74a23c1cbd4fab11c69435a7d3e5f102db2d`

Tags:
- `repository-tooling`

Contract:
- 实体快照的来源指纹需要完整枚举相关输入，包括被 Git 忽略的 Rust 测试夹具。

Proves:
- 改写被 Git 忽略的 Rust 测试夹具会改变指纹；只改另一工具的 Markdown 夹具时指纹不变。
- 模拟 Git 退出 0 且输出有效路径，但同时报告目录无法读取，指纹计算以枚举错误结束。
