### Case DECISION-STAGE-PENDING-ONLY-001: Decision domain 暂存定位并清理旧 pending 路径

Tests:
- `test:f1e9299388a0ae499f798e9db5d77747a72424fa463ca02dd181c10d11633e0b`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `decision-records`

Contract:
- 从 pending 发现的路径必须可可信定位，域暂存可清除所选身份的旧 pending 路径。

Proves:
- 无索引投影时调用 Decision domain 选择器，标准 pending 路径可用于解析 ID，缺少可信定位时拒绝。
- HEAD、pending 与工作区路径不同时，真实 Git 的 domain 暂存清除所选旧 pending 正文，并补入当前正文。
