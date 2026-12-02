### Case INVESTIGATION-STAGE-UNSELECTED-REPRESENTATIONS-001: 保留未选可执行资源与链接快照

Tests:
- `test:070c4c57fc1d97c7a5afe568cbb1e25d3326249bcae89568eb71c895a0358a59`
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`
- `version-control`

Contract:
- 选择暂存时未选 pending 可执行文件和符号链接表示必须保持。

Proves:
- 共享 Git 发布验证未选可执行文件与符号链接的 mode 和 OID 保持；调查 domain 验证未选资源的 OID 保持。
