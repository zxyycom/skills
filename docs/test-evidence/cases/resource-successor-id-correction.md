### Case RESOURCE-SUCCESSOR-ID-CORRECTION-001: 按 ID 订正不虚构版本或猜测当前版

Tests:
- `test:4d19b4683bb206e163f9c56a79fdd4ea07789aeab90193ad1e0a27a2beaf0156`
- `test:b4ebc8a164c9ca1214228a6bd32c42cdecc60c10338b6d825751577d7359cb63`

Tags:
- `resource-records`

Contract:
- 旧式裸 ID 可按预期旧值修改零版本逻辑记录本身；对有版本的记录，只能订正唯一可定位的版本。

Proves:
- 零版集合拒绝错误旧值，合法更新后重开仍无版本、无当前指针，确切 ref 不可用；单版改变命中快照，多版拒绝为歧义。
