### Case DECISION-RELATION-SUMMARY-003: New binds a summary after selector resolution

Tests:
- `test:41aa45138aa39be3212f03df6301535766ab5eae796833cbcbbfa9a93c9251d9`
- `test:f754be834cb65b05e14d5fe9f01e5dc01c2258895b6d098d0d7d0cec7642c443`
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `decision-records`

Contract:
- 决策 new action 在每个 relations 边直接提供 target 与可选 summary；持久化只写清理后的合法摘要。

Proves:
- 真实决策 batch 分别处理全空白、边缘空白、内部换行和长度边界；独立领域事务核对 name、完整 ID 与歧义目标的解析。
- 真实调查 batch 证明逐边摘要中的等号保持，不被误拆成第二个 selector。此节点不约束 YAML 输出字段顺序。
