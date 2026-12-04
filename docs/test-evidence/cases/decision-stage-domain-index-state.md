### Case DECISION-STAGE-DOMAIN-INDEX-STATE-001: Domain 暂存按可信定位并保留调用方索引

Tests:
- `test:17dd4e193073402bf5e8d28074561d602b15ae81e1aee4d613955168b634e777`
- `test:2eeeb3f4dc0d0583f1eccdf670e93b4d90f84e2d79193889187e5881e5bcde51`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`

Tags:
- `decision-records`

Contract:
- Domain scope 按可信定位处理所选来源，不覆盖调用方已有的 pending 索引。

Proves:
- 真实 Git 对照 H/P/W 三处路径：按 P 定位清除旧正文，并暂存所选删除和当前正文，保留 P 的索引正文和未选 pending；工作区索引原字节不变。
- 逻辑单元另验证坏 P 投影只在 domain scope 容错，以及旧路径捕获的正文身份必须属于该路径的所选 owner。
