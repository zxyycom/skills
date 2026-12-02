### Case DECISION-STAGE-METADATA-COMPATIBILITY-001: 暂存拒绝不兼容集合revision

Tests:
- `test:847390706dd5a8df6d34d2859d3d26042470385ff9ec17d1c0ddfaf3c091395c`

Tags:
- `decision-records`

Contract:
- pending 和工作区索引的集合 revision metadata 不兼容时 index/all 不能组合投影。

Proves:
- 逻辑合成以相同 H/W 和不同 P 元数据为输入：index/all 拒绝，domain 不产生索引更新；不启动 Git。
