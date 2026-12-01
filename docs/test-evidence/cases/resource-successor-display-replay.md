### Case RESOURCE-SUCCESSOR-DISPLAY-REPLAY-001: 已发布后重试仅补卡片展示

Tests:
- `test:6dcc743a66806d8c51a2e2678bef560c340b9c670242437b9570fa24880c8b7e`

Tags:
- `resource-records`

Contract:
- 发布成功但卡展示失败时，重试不能再次导入或重写固定索引。

Proves:
- 模拟卡保存失败，回执指明已发布及待补卡号；恢复后同摘要重试返回 applied，卡名变为目标值，Add 和索引替换次数不再增加。
