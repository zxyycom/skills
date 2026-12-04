### Case GATE-TOOL-PROOF-COMPONENTS-001: 复用收据须匹配工具指纹

Tests:
- `test:868e1fdf6093a03f93a9728cc52f50a9a9dacc4385b1bda61f035d76802cb91a`

Tags:
- `repository-tooling`

Contract:
- 复用检查收据时，除整体指纹外，记录的工具集合及各工具指纹也须匹配。

Proves:
- 保持整体指纹不变，在收据中多记一个工具或写错 TypeScript 指纹。两种情况下，计划都重新选择类型检查和 TypeScript 工具。
