### Case RESOURCE-EAGLE-LEGACY-READ-ONLY-001: 未绑定固定 ID 时空库维护不创建旧指针

Tests:
- `test:3a46305a6d9d53953fa2207c90fe0260af1660183746e75f1c8702c8b1bfae78`

Tags:
- `resource-records`

Contract:
- 未绑定固定 ID 的普通维护可以只读检查空库，不能沿旧路径创建指针。

Proves:
- 空库的普通候选可预演准备，但应用被拒绝，库仍为空，无导入、更新或替换。
