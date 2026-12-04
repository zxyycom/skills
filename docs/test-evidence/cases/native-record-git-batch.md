### Case NATIVE-RECORD-GIT-BATCH-001: Git 批量读取精确历史路径及 SHA-256 小预算回退

Tests:
- `test:02ce427177f387af338addd74ccd6c22b5217055506e3c2915d4a2584530168c`
- `test:22851be9c54d65d7a9c3435330b024755bc69504776d61fae883c509c6e01b57`

Tags:
- `record-rust`

Contract:
- 固定历史按原路径和所选对象读取；批量响应超预算不得丢失可逐项验证的 blob。

Proves:
- 真实 Git 提交引用未存入对象库的 blob 时，仍取到带空格、中文和方括号的精确路径及其预期字节；把缺失 blob 对应的路径选入同一读取则失败。
- 真实 SHA-256 仓库以低于批量响应头的预算读取两个 blob，按预期 OID 和各自字节核验。
