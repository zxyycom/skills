### Case RESOURCE-EAGLE-FORMAL-TITLE-001: 无名记录只在显式维护检查

Tests:
- `test:3476439f0a1701a02e2160fc54dd1e3d655b4e64e476431063eec0c566f36a50`

Tags:
- `resource-records`

Contract:
- 日常固定索引要求每条资源与集合有非空正式标题，不从原件名推断。结构有效的索引允许显式检查缺失或非法标题，不改变索引或日常镜像。

Proves:
- 两份独立 v2 固定索引分别包含缺标题但有原件名的资源、只有空白标题的集合。日常读取拒绝且不创建镜像，显式维护检查列出对应记录 ID。
