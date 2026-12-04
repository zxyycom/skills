### Case RESOURCE-EAGLE-PRIVATE-SETTINGS-ACL-001: Windows 原件服务拒绝向所有人开放的设置

Tests:
- `test:544b890f516cc848d9753f77fb8bb892eeedb6c43f2cc7a3940619b5be347ecb`

Tags:
- `resource-records`

Contract:
- Windows 设置快照不得对未经授权的主体可读，权限不符时拒绝使用快照。

Proves:
- Windows 设置入口正常写入并读回私有快照。给同一临时文件添加 Everyone 读取权限后，读取失败并报告 ACL 不再私有。该节点在非 Windows 平台显式跳过。
