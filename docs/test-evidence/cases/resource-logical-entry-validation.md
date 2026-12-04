### Case RESOURCE-LOGICAL-ENTRY-VALIDATION-001: 任一逻辑入口都不能指向工作区外

Tests:
- `test:2df6c0feb447e2a612a8a30b20db7e695c44913c0afaf980eeb9e7b65ce55e4b`

Tags:
- `resource-records`

Contract:
- 工作区相对路径约束适用于版本中的每个入口。

Proves:
- 带两项入口的真实 Markdown 记录，第一项目录合法而第二项文档越界，重建拒绝并定位来源记录的 `entries[1].path`。
