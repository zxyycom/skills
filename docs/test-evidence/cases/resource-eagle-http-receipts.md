### Case RESOURCE-EAGLE-HTTP-RECEIPTS-001: CLI 本机替换请求与回执分类

Tests:
- `test:154c95e20ba52169322239dbc4c825489795aa1cec8e2b5af07ee6e92d0e4f7f`
- `test:2370c61e6a3ae74613839bb12df2f1db50b0e4d85123fced8367fb0ab526bea7`
- `test:8059bc4d0846f0e9e0f2d64d021ef95da010423f1f982c5de09624d4fb6e0f37`
- `test:efca5484a1266782f4cd8b9b2bb56c3c782dab06b8db5d0fdd85c93f295c1ba6`

Tags:
- `resource-records`

Contract:
- 替换只向同库本机读写会话提交一次。稳定会话中的完整 `202 submitted` 表示插件已接手，SDK 前明确拒绝归为 `not_invoked`，发送后结果不明归为 `unknown`。

Proves:
- 合成回环对端在握手的同一连接上收到一次 `POST /v2/replace`，核对 Bearer、同库同条目、Unicode 源路径和可选摘要的省略，完整 `202 submitted` 归为 `Submitted`。
- 丢失回执，或收到 `202 submitted` 后发现会话已撤销，均得到 `Unknown`。对端收到原样提供的旧摘要，且未收到重发。
- 在内存解析层区分旧插件不支持、占用、SDK 前拒绝和调用后未知，保留有效阶段与诊断。拒绝旧 `applied`、状态码与 JSON 不匹配、帧长度错误、歧义 JSON 和阶段与状态矛盾的回执。
