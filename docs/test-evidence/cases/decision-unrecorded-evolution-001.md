### Case DECISION-UNRECORDED-EVOLUTION-001: 显式确认后归档未记录的修订前序

Tests:
- `test:78f3633c1a1a2896873a7f916c2cae66b7dfdcd4343d36993afe4b6206db3a36`

Tags:
- `decision-records`

Contract:
- 明确接受保留尚未进入 Git HEAD 的前序历史后，修订仍须归档真实前序并保留关系。

Proves:
- 在真实空 HEAD 仓库中，以 `keep_unrecorded_history` 运行实际提交；旧活动路径消失，归档文件存在，索引中前序为 `archived` 且后继指向原 ID。
