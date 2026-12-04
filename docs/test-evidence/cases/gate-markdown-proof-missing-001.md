### Case GATE-MARKDOWN-PROOF-MISSING-001: Markdown 内容证明的旧路径归属

Tests:
- `test:69a04e86ba830eb55231fa1e529c68947f181447c0e1b98fb36a07f22d67e09c`

Tags:
- `repository-tooling`

Contract:
- 已删除 tracked 根或额外 Markdown 的 missing 路径仍有合法规则归属，但不属于当前原生源集合。

Proves:
- 删除 Git 已跟踪的 `extra/tracked.markdown` 后，该路径记录为 `missing` 而非未知归属；计划选择 lint，发布 receipt 后稳定输入可复用。
