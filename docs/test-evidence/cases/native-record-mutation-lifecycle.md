### Case NATIVE-RECORD-MUTATION-LIFECYCLE-001: 决策归档门禁与再激活

Tests:
- `test:009f623850f1dd0e0bd8b6e8d53eabe0f25640126bb0040603accce4e8c6e2ff`
- `test:17718bf8707a8a20ad8a4adf28592264cc5321584fe6a99a0438ec0a1e750774`

Tags:
- `record-rust`

Contract:
- 归档受前序历史确认约束；再激活须将来源和索引一起迁回活动状态。

Proves:
- 归档规划拒绝重复选择和不可用历史；明确确认可允许归档已知未记录的决策。
- 实际再激活事务使归档来源消失、活动路径获得文件，已发布索引为 `active`、`aligned`。
