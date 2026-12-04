### Case RESOURCE-TRACE-EXACT-MAIN-001: 追溯区分显式主成员、具名成员和裸版本

Tests:
- `test:f590369f645c35385d0d93911ef72e51ed30d906857b27199d5130159412fb3d`

Tags:
- `resource-records`

Contract:
- 显式成员只查该文件的下游；裸版本仅在要求展开时汇集该版成员关系。

Proves:
- 在同一份图上分别以 `#main`、具名成员和裸版本运行查询并核对边及 anchor；只有裸版本加展开时纳入兄弟成员的下游。
