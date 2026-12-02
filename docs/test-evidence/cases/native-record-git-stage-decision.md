### Case NATIVE-RECORD-GIT-STAGE-DECISION-001: 决策正文及删除的选择性 stage

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`
- `test:17dd4e193073402bf5e8d28074561d602b15ae81e1aee4d613955168b634e777`
- `test:2eeeb3f4dc0d0583f1eccdf670e93b4d90f84e2d79193889187e5881e5bcde51`
- `test:8e04a89efdad881a8bf7d40098a91f5c066c0038ae3670ae00cdbb1f3e881bac`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `record-rust`

Contract:
- 决策 stage 只能更新选择的正文和索引相关路径。

Proves:
- 真实 Git 对照 HEAD、pending 和工作区，验证 domain 与 all 的正文、删除和旧路径更新，保留未选 pending。
- 逻辑测试验证域暂存容许损坏索引但写索引不容许，并验证选择器与 pending 旧正文的所有权边界。
