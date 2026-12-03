### Case RESOURCE-EAGLE-HTTP-PLUGIN-001: 替换插件执行前拒绝与 SDK 结果未知

Tests:
- `test:992542602e7335beb1dda2ba821c689de8b7f6380da34d858e1101c2a74c9d8b`

Tags:
- `resource-records`

Contract:
- HTTP 插件在调用 SDK 前拒绝不合规请求和竞争写入；SDK 结果未知不报告为已确认。

Proves:
- Cargo 节点运行隔离 Node 夹具。SDK 替身返回 true 时收到有长度的 replaced；返回 undefined 或抛异常时收到 unconfirmed。
- 错误认证、来源、路由、媒体类型、摘要、文件或条目以及超长请求均不增加 SDK 调用；已有替换在途或暂停查找后关闭服务时，额外写入被拒绝。
