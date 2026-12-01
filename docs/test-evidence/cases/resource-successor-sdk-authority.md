### Case RESOURCE-SUCCESSOR-SDK-AUTHORITY-001: 卡服务只接受当前计划和匹配原件

Tests:
- `test:271094ad9cbd6a227fbce068b45896d423b58c6fc4563b563385c50d15ec4d9e`
- `test:95477169a6c223d863d7e81df9b07c6cb121818b7ed000b94598361d74db1b25`

Tags:
- `resource-records`

Contract:
- 即使绕过调用端计划检查，伴随服务也必须自行核对已发布的准确计划和原件。

Proves:
- 直接向离线伴随服务提交被改名的计划，另用正确计划但改变原件字节；两者都被拒绝，卡名及 SDK 写入计数不变。
- 缺 filename 的旧备注即使卡名和文件字节都相符，真实 basename 不符仍须拒绝且整卡不变；仅恢复正确 basename 后保存一次并回读，备注不补造文件名。
