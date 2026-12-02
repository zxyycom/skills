### Case RESOURCE-SUCCESSOR-ID-CORRECTION-001: 按 ID 订正不虚构版本或猜测当前版

Tests:
- `test:4d19b4683bb206e163f9c56a79fdd4ea07789aeab90193ad1e0a27a2beaf0156`
- `test:b4ebc8a164c9ca1214228a6bd32c42cdecc60c10338b6d825751577d7359cb63`

Tags:
- `resource-records`

Contract:
- 裸 ID 可按预期旧值修改无版本且无沿革的逻辑记录自身；有版本的记录必须指定确切整版 ref，不能猜测版本。

Proves:
- 零版集合拒绝错误旧值，合法更新后重开仍无版本、无当前指针，确切 ref 不可用；单版与多版的裸 ID 订正均被拒绝。
