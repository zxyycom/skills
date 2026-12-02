### Case DECISION-STAGE-PENDING-ONLY-001: Stage 清理可定位旧路径并拒绝失定位 pending 身份

Tests:
- `test:01b3816ffcec8cbbf786bd24060a09f08bd40823da097a002acf3647b3f89563`
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `decision-records`

Contract:
- stage 可按可信 locator 定位并清理 pending-only 来源；失去可信定位时拒绝，恢复 locator 后可清理。

Proves:
- 真实 all 中清理已从工作区删除的 canonical pending-only 来源；逻辑节点验证缺少可信 locator 的选择拒绝，真实 domain 补证 W/P/H 之间的旧路径清理。
