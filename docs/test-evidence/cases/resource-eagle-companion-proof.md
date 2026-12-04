### Case RESOURCE-EAGLE-COMPANION-PROOF-001: 发出敏感请求前验证本机伴随服务身份

Tests:
- `test:61efb92ed4885e66e30eb9b5db5642ad85add5b289a3156d2c8250bb78d1003b`
- `test:80c561a897bd88ade88a10136cf0f7828303be8d299bd33cc8ccee21bd091dcb`
- `test:bc4042fa44f03067a9d1c65eb1d771b9de326cccfd837ad06971ae45161cea84`

Tags:
- `resource-records`

Contract:
- CLI 先在同一连接上验证伴随服务的会话证明，再发送凭据与请求正文。错误服务身份属于 SDK 调用前拒绝。
- 自动端口上的活动插件服务响应不带凭据的挑战，证明绑定会话 token、实际端口和 nonce。

Proves:
- Rust 对固定合成凭据、端口和 nonce 生成的证明与独立 Node HMAC 向量一致。返回格式正确但证明错误的回环对端只收到无认证头、无正文的挑战，之后收到 EOF。CLI 结果为 `NotInvoked`，未另开连接。
- Node 插件实际绑定系统分配的回环端口。无凭据的固定 nonce 挑战得到 `200`、`text/plain`、64 字节固定长度和 `keep-alive`，正文与按实际端口计算的 Web Crypto HMAC 一致。
