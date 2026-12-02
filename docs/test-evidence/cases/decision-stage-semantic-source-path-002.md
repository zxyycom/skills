### Case DECISION-STAGE-SEMANTIC-SOURCE-PATH-002: stage ignores an invalid former ID basename after an ID keeps a semantic sourcePath

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`

Tags:
- `decision-records`

Contract:
- 已索引 ID 按 sourcePath 选择，未选择的同 name basename 非法正文不阻断。

Proves:
- 真实 all 以 semantic-current.md 暂存已同步的来源；另一无效的未选正文不进入 pending。
