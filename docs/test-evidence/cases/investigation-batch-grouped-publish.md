### Case INVESTIGATION-BATCH-GROUPED-PUBLISH-001: 有关系的调查共同发布须位于同一动作

Tests:
- `test:7765a58d027deffa8e92062902289d4809fb7f7cff9f305933e25e1dd7b8df96`

Tags:
- `investigation-report`

Contract:
- 共同选中才能闭合当前关系；将目标分到后续 publish 项不能补足前一项。短 publish 与对应 YAML 动作使用相同的领域前提和效果。

Proves:
- 一份申请中的两个单项 publish 失败且第二项未执行，私有候选逐字节不变、无正文发布或索引。
- 同一 publish action 共同选两目标成功，索引保存跨目标关系；与短 publish 预演和应用的领域结果分别相同，预演零写，实际发布后的正文及索引逐字节一致。
