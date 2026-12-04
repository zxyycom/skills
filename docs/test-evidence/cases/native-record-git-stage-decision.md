### Case NATIVE-RECORD-GIT-STAGE-DECISION-001: 决策 domain 暂存协调所选来源与 pending

Tests:
- `test:17dd4e193073402bf5e8d28074561d602b15ae81e1aee4d613955168b634e777`
- `test:2eeeb3f4dc0d0583f1eccdf670e93b4d90f84e2d79193889187e5881e5bcde51`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `record-rust`

Contract:
- 决策 domain stage 更新所选来源，不改写调用方的 pending 索引或未选 pending。

Proves:
- 真实 Git 对照 HEAD、pending 和工作区，更新选中正文、清除旧 pending 路径与所选删除，保留未选 pending、暂存索引投影及工作区索引字节。
- 逻辑测试验证坏 pending 投影只在 domain 容错、按各 scope 解析选择器、旧路径正文必须属于该路径的所选 owner。
