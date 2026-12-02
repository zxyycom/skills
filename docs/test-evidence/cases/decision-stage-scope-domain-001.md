### Case DECISION-STAGE-SCOPE-DOMAIN-001: stage --scope domain writes only formal Markdown and preserves the pending index

Tests:
- `test:8e04a89efdad881a8bf7d40098a91f5c066c0038ae3670ae00cdbb1f3e881bac`
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`

Tags:
- `decision-records`

Contract:
- stage --scope domain 只写所选正式 Markdown，pending 索引按当前字节原样保留。

Proves:
- 真实 domain 更新所选 Markdown，并把索引报告为 caller-owned。原生节点验证索引对象不可读时 OID 保持，CLI 组合另验证可读索引字节保持。
