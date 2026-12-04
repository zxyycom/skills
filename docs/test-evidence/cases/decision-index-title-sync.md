### Case DECISION-INDEX-TITLE-SYNC-001: 已发布标题在显式同步前不变

Tests:
- `test:6aa14cc7d926e585704b7ce7b4c525c446e24d79d3a9b8c9e675e43eca83ecb8`

Tags:
- `decision-records`

Contract:
- 手改正文标题不更新已发布投影；全量 sync-index 后才使用新标题。

Proves:
- 真实 CLI 手改正文后，以不带 selector 的 `show` 读取列表投影仍得到旧标题，索引字节不变；成功全量同步后同一查询返回新标题。
