### Case RESOURCE-BATCH-CAPABILITY-001: 全批能力预检

Tests:
- `test:43152acd0a9b34690007f1b2df1fda945908664e97b27d1a205551c5e7ea4c3f`
- `test:795493c899af90bd9ae2f3aba0179e1a9f853101482671e12e0125fa90008464`
- `test:e2cc23049bd14f42c1a7e61e7e09b2fcdee385e42aa67596f53c1ac714b9a64f`
- `test:f6792ca0c1343c5af7efc426029c825816eafc121e9be33d87719175fecd87ad`

Tags:
- `resource-records`

Contract:
- 已知不支持的操作在本批首项写入前阻断，不能创建应用日志。

Proves:
- 后置不支持操作不触发准备或提交；真实 Markdown 后置关系、标题或不可无损改写的卡片都阻止前项，卡片、索引和恢复目录不变。
