### Case TEST-EVIDENCE-PROJECT-CACHE-DRIFT-001: 项目目录检查检测到源漂移时拒绝发布缓存

Tests:
- `test:2d0029e18c79f559036fc6bbab5e4712d0e0f5ca2e045796e60ff658a59972b8`

Tags:
- `repository-tooling`

Contract:
- 目录检查重建清单时必须复核测试源。源漂移阻断覆盖验收与新缓存发布。

Proves:
- 注册期间源文件被实际改写。即使 Case 覆盖注册实体，目录检查仍返回 `project.source-drift`，缓存目录未生成。
