### Case DECISION-STAGE-SCOPE-DOMAIN-DELETION-001: stage --scope domain writes a deletion for a baseline-only ID without touching the pending index

Tests:
- `test:17dd4e193073402bf5e8d28074561d602b15ae81e1aee4d613955168b634e777`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`

Tags:
- `decision-records`

Contract:
- domain scope 暂存所选正文删除，不改 pending 索引。

Proves:
- 真实 Git 中所选正文被删除且工作区索引不再含该身份；domain 清除对应 pending 正文，保留原索引字节与无关 pending。
