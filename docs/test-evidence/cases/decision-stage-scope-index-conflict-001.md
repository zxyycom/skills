### Case DECISION-STAGE-SCOPE-INDEX-CONFLICT-001: 索引暂存以既有 pending 投影为基底

Tests:
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`

Tags:
- `decision-records`

Contract:
- index scope 以合法 pending 索引为组合基底，用本次所选的发布投影替换对应条目，未选 pending 条目保持。

Proves:
- 逻辑合成以既有 pending 投影为基底，刷新所选项，保留未选 pending 项及其来源版本；真实调查索引入口验证固定历史、工作区和 pending 不同时的同一合成规则。
