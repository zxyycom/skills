### Case RESOURCE-BATCH-CAPABILITY-001: 全批能力预检

Tests:
- `test:795493c899af90bd9ae2f3aba0179e1a9f853101482671e12e0125fa90008464`
- `test:beebcc4eedcc5edd20dc0863be69798e9225e65d23f92ecf98716b30674ff517`
- `test:e2cc23049bd14f42c1a7e61e7e09b2fcdee385e42aa67596f53c1ac714b9a64f`
- `test:f6792ca0c1343c5af7efc426029c825816eafc121e9be33d87719175fecd87ad`

Tags:
- `resource-records`

Contract:
- 已知不支持的操作在本批首项写入前阻断。

Proves:
- 后置不支持操作不触发准备或提交；真实 Markdown 后置关系、标题或不可无损改写的卡片都阻止前项，卡片和索引不变。
