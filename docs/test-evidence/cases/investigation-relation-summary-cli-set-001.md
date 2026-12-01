### Case INVESTIGATION-RELATION-SUMMARY-CLI-SET-001: 调查关系输入保留逐边摘要与各组的显式空集合

Tests:
- `test:c11c059f28339e9b9d5811f1ca974d33947e7568e0aff15e38402fe47396070f`

Tags:
- `investigation-report`

Contract:
- set-relations 的 sources 各自表达完整替换，摘要只属于所在边。

Proves:
- 请求解码保留首组目标与含等号的逐边摘要、第二组显式空集合；不把摘要另作独立选择器，也不执行事务。
