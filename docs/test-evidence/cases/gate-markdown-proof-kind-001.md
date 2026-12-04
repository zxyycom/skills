### Case GATE-MARKDOWN-PROOF-KIND-001: Markdown 内容证明的类型身份

Tests:
- `test:48f43b9e7e9d22c18e79a042fae95da8473655fe21867567e4ebf1b46554ae0a`

Tags:
- `repository-tooling`

Contract:
- 同名目录替换普通 Markdown 文件后，维护文件集合已改变，原 lint 证明失效。

Proves:
- 根 Markdown 文件被同名空目录替换后，该路径不再进入快照，计划选择 lint。
