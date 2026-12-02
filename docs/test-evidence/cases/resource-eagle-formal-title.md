### Case RESOURCE-EAGLE-FORMAL-TITLE-001: 无名记录只在显式维护检查

Tests:
- `test:3476439f0a1701a02e2160fc54dd1e3d655b4e64e476431063eec0c566f36a50`

Tags:
- `resource-records`

Contract:
- 日常固定索引要求每条资源与集合有非空正式标题，不从原件名推断。结构有效的索引允许显式检查缺失或非法标题，不改变索引或日常镜像。

Proves:
- v1 固定索引日用读取先报告需要迁移，不创建镜像；显式固定项检查仍能列出缺失或非法标题的记录 ID，不以原件名补写。
