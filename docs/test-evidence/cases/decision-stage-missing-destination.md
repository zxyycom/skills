### Case DECISION-STAGE-MISSING-DESTINATION-001: 暂存不将缺失新位置冒充同步删除

Tests:
- `test:7f450de54f7eb32398ad70206830a60d65f95e185d1b06d8f1499a56be8f0d9f`

Tags:
- `decision-records`

Contract:
- 发布投影仍指向所选 ID 时，缺失当前来源不得冒充已同步删除。

Proves:
- 实际文件系统采集在发布索引仍指向所选身份而文件缺失时拒绝；另一个同 ID 的普通文件不能掩盖缺失。
