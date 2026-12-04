### Case RESOURCE-SUCCESSOR-ID-CORRECTION-001: 有版本的记录不能按裸 ID 订正

Tests:
- `test:b4ebc8a164c9ca1214228a6bd32c42cdecc60c10338b6d825751577d7359cb63`

Tags:
- `resource-records`

Contract:
- 有版本的记录必须指定确切整版引用，不能用裸 ID 猜测版本。

Proves:
- 对迁移旧记录的单版与多版快照，按同一裸 ID 起草元数据订正均失败，错误要求确切引用。
