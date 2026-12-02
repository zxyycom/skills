### Case INVESTIGATION-STAGE-LITERAL-RESOURCE-MEMBER-001: 完整资源树保留普通未引用文件名

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- 所选 owner 树中未引用的安全普通文件名可包含空格，并可暂存新增与删除。

Proves:
- 同一真实 domain 操作暂存一个含空格的未引用资源，并清除另一条只在 pending 存在、已从工作区删除的含空格资源。
