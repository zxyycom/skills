### Case INVESTIGATION-STAGE-DELETION-KNOWN-LOCATION-001: 拒绝已知旧位置仍存在的未同步来源

Tests:
- `test:7f450de54f7eb32398ad70206830a60d65f95e185d1b06d8f1499a56be8f0d9f`
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- 缩小删除身份发现范围不允许忽略已知受管路径的未同步来源。

Proves:
- 共享来源采集以真实文件验证旧路径仍存在但工作区索引已无 owner 时拒绝；调查 domain 的真实 Git 批次验证已从工作区移除的旧路径进入暂存删除。
