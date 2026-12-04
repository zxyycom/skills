### Case RESOURCE-EAGLE-HTTP-RECEIPTS-001: CLI 本机替换请求与回执分类

Tests:
- `test:154c95e20ba52169322239dbc4c825489795aa1cec8e2b5af07ee6e92d0e4f7f`
- `test:2370c61e6a3ae74613839bb12df2f1db50b0e4d85123fced8367fb0ab526bea7`
- `test:8059bc4d0846f0e9e0f2d64d021ef95da010423f1f982c5de09624d4fb6e0f37`
- `test:efca5484a1266782f4cd8b9b2bb56c3c782dab06b8db5d0fdd85c93f295c1ba6`

Tags:
- `resource-records`

Contract:
- 替换只向同库本机读写会话提交一次；稳定会话中的完整 `applied` 确认写入，明确 SDK 前拒绝才是 `not_invoked`，其余不确定结果禁止盲重放。

Proves:
- 合成回环对端在握手的同一连接上收到一次 `POST /v1/replace`。完整成功回执确认写入，测试核对 Bearer、同库同条目、Unicode 源路径和可选摘要的省略。指定的旧摘要按值发送。
- 丢失回执或发送后撤销会话都得到 `unknown`，包括已收到 `applied` 却失去会话时，对端没有收到重发。
- 在内存解析层区分 busy、SDK 前拒绝和调用后未知，保留有效的阶段与错误详情。拒绝长度不符、类型错误、重定向、歧义 JSON 和阶段与状态矛盾的回执。
