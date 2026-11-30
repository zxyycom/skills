### Case RESOURCE-EAGLE-LEGACY-READ-ONLY-001: 未绑定固定 ID 的旧库只读边界

Tests:
- `test:3a46305a6d9d53953fa2207c90fe0260af1660183746e75f1c8702c8b1bfae78`
- `test:e1a3ef4547e945f26d5ce6f68dc91a6a086ebaf356c599b66f026529874cb390`

Tags:
- `resource-records`

Contract:
- 未绑定固定 ID 的候选可以兼容读旧库，不可沿旧路径发布指针。

Proves:
- 旧库夹具先初始化，再启用候选兼容边界：当前索引可读，登记准备被拒绝，无额外导入、更新或替换。
- 空库的普通候选可预演准备，但应用被拒绝，库仍为空，无导入、更新或替换。
