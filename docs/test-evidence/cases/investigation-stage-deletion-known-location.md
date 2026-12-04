### Case INVESTIGATION-STAGE-DELETION-KNOWN-LOCATION-001: 暂存来源采集拒绝仍存在的旧来源路径

Tests:
- `test:7f450de54f7eb32398ad70206830a60d65f95e185d1b06d8f1499a56be8f0d9f`

Tags:
- `investigation-report`

Contract:
- 源采集不能忽略仍存在的已知旧路径，或用另一同 ID 文件替代。

Proves:
- 直接在决策 fixture 调用共享来源采集：有索引定位但路径缺失时报告缺失；已去掉索引定位但旧路径仍存在时报告 `obsolete selected path still exists`，另一同 ID 文件的字节保持。
