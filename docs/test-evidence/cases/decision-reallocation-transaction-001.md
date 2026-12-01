### Case DECISION-REALLOCATION-TRANSACTION-001: 稀疏重划提交与前序归档

Tests:
- `test:9bffb128cdc9fc093743a4dac03e6087f745c4c52f29483675891bfb3842e484`

Tags:
- `decision-records`

Contract:
- evolve 接受连通稀疏多前序多后继重划，归档活动前序并分别确认后继 alignment。

Proves:
- 真实 batch 对只选一个后继的 evolve 预演拒绝，并保留索引与两个活动前序；选择两个后继提交后报告前序归档及后继建立，索引后继对齐各异、保留 2+1 条稀疏边及摘要，最终图验证成功。
