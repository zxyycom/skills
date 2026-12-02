### Case DECISION-STAGE-DOMAIN-INDEX-STATE-001: 领域暂存保留调用方索引并校验所选旧身份

Tests:
- `test:17dd4e193073402bf5e8d28074561d602b15ae81e1aee4d613955168b634e777`
- `test:2eeeb3f4dc0d0583f1eccdf670e93b4d90f84e2d79193889187e5881e5bcde51`
- `test:8e04a89efdad881a8bf7d40098a91f5c066c0038ae3670ae00cdbb1f3e881bac`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`

Tags:
- `decision-records`

Contract:
- domain scope 按可信 H/W/P 定位所选来源，验证已定位旧正文身份，并保留调用方拥有的 pending 索引。

Proves:
- 真实 Git 验证不可读 P 索引 OID 保持，并验证 H/P/W 定位不同时按 P 定位清除旧正文。逻辑节点验证坏 JSON 仅在 domain 可容错、旧正文不属于路径的所选身份则拒绝。
