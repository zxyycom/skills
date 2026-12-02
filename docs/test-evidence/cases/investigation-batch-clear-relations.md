### Case INVESTIGATION-BATCH-CLEAR-RELATIONS-001: 显式清空选中报告的关系

Tests:
- `test:f80d06bdd927ce81ec993631cbb24e10f9918794aaff22634c735a85c7a4d29e`

Tags:
- `investigation-report`

Contract:
- set-relations 的显式空列表清空对应来源且不改未选报告。

Proves:
- 真实 batch 清空已写入的关系，review 暴露旧摘要与空 after；实际 Markdown 与索引中选中关系为空，另一报告字节和索引关系保持。
