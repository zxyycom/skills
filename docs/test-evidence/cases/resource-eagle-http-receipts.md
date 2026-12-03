### Case RESOURCE-EAGLE-HTTP-RECEIPTS-001: CLI 本机替换请求与回执分类

Tests:
- `test:154c95e20ba52169322239dbc4c825489795aa1cec8e2b5af07ee6e92d0e4f7f`
- `test:2370c61e6a3ae74613839bb12df2f1db50b0e4d85123fced8367fb0ab526bea7`

Tags:
- `resource-records`

Contract:
- 替换只向同库本机读写会话提交一次；稳定会话中的完整 `applied` 确认写入，明确 SDK 前拒绝才是 `not_invoked`，其余不确定结果禁止盲重放。

Proves:
- 合成回环对端仅收到一次 `POST /v1/replace`，核对 Bearer、同库同条目、Unicode 源路径及有值才发送的旧摘要。
- 稳定会话区分 `applied`、明确拒绝、busy 和 `unknown`。回环分别观察到发送后撤销、丢回复和畸形回复映射为未知且不重发；其余长度、类型、重定向、JSON 及状态组合在回执解码边界独立判拒。
