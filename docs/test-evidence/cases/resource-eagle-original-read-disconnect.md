### Case RESOURCE-EAGLE-ORIGINAL-READ-DISCONNECT-001: 原件查询断开后释放同条目替换资格

Tests:
- `test:6d9f960bed5d3866ced44b5738034c8904fad81dc48b57da1f8eba0196968295`

Tags:
- `resource-records`

Contract:
- 同库同条目的原件读取与替换不得重叠。客户端在 SDK 查询阶段断开、尚未取得原件句柄时，写入无需等待失去消费者的查询完成。

Proves:
- 回环客户端挂起同条目的 SDK 查询，此时竞争替换报告 `409 BUSY` 且未调用 SDK 替换。等待服务端确认原件连接断开，查询仍未完成，再发替换即收到 `202 submitted`，且 SDK 替换恰好调用一次。不依赖固定等待，也不使用真实 Eagle 库。
