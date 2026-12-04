### Case RESOURCE-BATCH-CAPABILITY-001: 不支持或不可无损写入的后项阻断全批

Tests:
- `test:795493c899af90bd9ae2f3aba0179e1a9f853101482671e12e0125fa90008464`
- `test:f6792ca0c1343c5af7efc426029c825816eafc121e9be33d87719175fecd87ad`

Tags:
- `resource-records`

Contract:
- 全批写入能力必须先核对；后项能力不满足时，合法前项也不得先写。

Proves:
- 真实 Markdown 后置标题修改或不可无损编辑的标签布局均阻止先前合法标签修改，来源和索引保持原字节。
