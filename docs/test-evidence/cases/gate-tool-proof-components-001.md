### Case GATE-TOOL-PROOF-COMPONENTS-001: 工具证明分量与生成前置共同约束复用发布

Tests:
- `test:32e8a1d8c2f5eda83ac363f5b94dbbc07a586abdb312b4c2702032ff88edd390`
- `test:868e1fdf6093a03f93a9728cc52f50a9a9dacc4385b1bda61f035d76802cb91a`

Tags:
- `repository-tooling`

Contract:
- Check receipt 只有在工具分量完整且精确一致时可复用；工具触发所需的生成前置属于实际执行集合，发布前必须全部通过。

Proves:
- 整体 Check 指纹未变时，增加额外分量或改错 TypeScript 分量仍使计划选择对应的检查和工具。
- Novel Cards receipt 缺失时，执行集合同时包含领域 consumer 与生成前置，前置标记 prerequisite-triggered；只报告 consumer 通过不能发布，全部通过后才可发布。
