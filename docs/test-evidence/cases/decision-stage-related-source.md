### Case DECISION-STAGE-RELATED-SOURCE-001: Stage 合成不刷新未选关系前序的投影

Tests:
- `test:af6ce8ae2c781bff5610ba670e196825f9486db1e203f6c73604fe88e8540502`

Tags:
- `decision-records`

Contract:
- All scope 合成索引时，关系前序未选则沿用 pending 投影。

Proves:
- 决策领域合成单元对照仅选后继和一并选择前序，前者保留 pending 的旧标题，后者取工作区新标题。
