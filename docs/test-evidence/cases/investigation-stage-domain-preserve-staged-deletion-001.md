### Case INVESTIGATION-STAGE-DOMAIN-PRESERVE-STAGED-DELETION-001: domain 暂存时保留写集之外的 staged 删除

Tests:
- `test:070c4c57fc1d97c7a5afe568cbb1e25d3326249bcae89568eb71c895a0358a59`
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- domain stage 不恢复未选路径的 staged 删除。

Proves:
- 共享 Git 发布测试保留未选文件的 staged 删除与工作区副本；调查 domain 测试保留已暂存的索引删除。
