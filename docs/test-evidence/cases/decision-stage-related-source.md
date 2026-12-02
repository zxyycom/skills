### Case DECISION-STAGE-RELATED-SOURCE-001: Stage 使用索引关系依赖而不验收未选正文

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`
- `test:af6ce8ae2c781bff5610ba670e196825f9486db1e203f6c73604fe88e8540502`

Tags:
- `decision-records`

Contract:
- all scope 用 pending 发布投影验证关系，未选相关来源不自动刷新。

Proves:
- 真实领域定义的逻辑合成用 pending 关系前序，只有同选前序才纳入新标题；另有真实 all 用例验证未选正文及投影不变。
