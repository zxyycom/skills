### Case INVESTIGATION-STAGE-DOMAIN-TREE-001: domain 暂存报告及所选 owner 的受管资源

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`

Contract:
- domain scope 选中报告及其受管理 owner 资源，保留未选 pending 并忽略 Git 排除的资源。

Proves:
- 真实 Git 暂存所选报告和 owner 资源的新增、修改及删除；保留执行位、未选 pending 和被忽略文件。
