### Case DECISION-ESTABLISHED-ALIGNMENT-001: 活动或归档的决策来源不得使用空对齐状态

Tests:
- `test:04a2b403b266a017aeccfea254943a7fcb7474d1fd49e61ec5e3ead988751ea3`

Tags:
- `decision-records`

Contract:
- 已建立记录不能沿用候选的 `alignment: null`。

Proves:
- 原生来源解析分别对 `active`、`archived` 比较 `aligned` 和 `null`，只有显式 `aligned` 的代表例通过。
