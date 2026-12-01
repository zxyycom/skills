### Case RESOURCE-SUCCESSOR-LEGACY-VERSION-001: 旧登记不能给已发布的后继追加原件或复用沿革版本号

Tests:
- `test:dbae3ed4a7c0dd4671d184c1beccc6d3aaca47edf1b3c27a3181efadfb7ad74f`

Tags:
- `resource-records`

Contract:
- 显式 ref 的旧登记不能绕过后继快照冻结和同沿革的版本号唯一性。

Proves:
- 对已换号的 43@v2 试加额外成员被拒；改用旧 ID 显式登记 42@v2 仍报 VERSION_CONFLICT。
