### Case NATIVE-RECORD-CLI-TXN-RESULT-001: 事务输出区分计划、失败与不确定结果

Tests:
- `test:92ffa1fcfb574599e5d13d92ba869bea70a44bf166dca1e4656a2759bf9c2383`
- `test:cda16fd18260f4c40c2a923c9d054ed881ccca4fb67b9f018b2c9c4fa5d2c567`

Tags:
- `record-rust`

Contract:
- 事务的机器结果不得把计划或未知状态冒充已写成果。

Proves:
- 调查更名计划不声明资源目录已移动；失败结果保留未知路径且不给出 review。
