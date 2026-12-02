### Case DECISION-STAGE-BOOTSTRAP-MISSING-001: 无 revision 的 Stage 拒绝不存在 ID

Tests:
- `test:b37b6d1c4f0bb55d2f224e45312110c04ceb7d7ee6f65b28ec1f4650da7ac8e6`
- `test:fe94a32cd96c4bbd8ddb8c886cb6ac05c74e70a2bc70843ebdf8e14659fa73ff`

Tags:
- `decision-records`

Contract:
- 没有 HEAD 时选择缺失 ID 不得写入 pending。

Proves:
- 真实 CLI 阶段验证没有既有 Git index 时只补入所选投影；逻辑选择节点另验证无可信定位的缺失 ID 返回未解析。
