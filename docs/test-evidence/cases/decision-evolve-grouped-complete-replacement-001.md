### Case DECISION-EVOLVE-GROUPED-COMPLETE-REPLACEMENT-001: Evolve 解码区分保留关系与显式清空

Tests:
- `test:aaf43f58a0dda90e6a34e61ac840bef948dc1c219d37e2298a4b3b2e1534d5ca`

Tags:
- `decision-records`

Contract:
- 每项后继可选择不覆盖原关系，或显式用空列表覆盖。

Proves:
- 两项后继均被解码；只有显式声明 `relations: []` 的后继生成一个空替换组，省略字段的后继不生成替换。
