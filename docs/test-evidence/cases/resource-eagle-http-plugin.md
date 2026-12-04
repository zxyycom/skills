### Case RESOURCE-EAGLE-HTTP-PLUGIN-001: 原件服务在 SDK 前校验凭据、绑定库和只读模式

Tests:
- `test:acf166436e61c64392e5a95c24f0a7a8325a3fdcfbdada36f7d87a4cf92f451f`

Tags:
- `resource-records`

Contract:
- 原件服务按会话凭据与绑定库授权，只读会话不授予替换权限；拒绝这些请求不撤销有效会话。

Proves:
- 直接启动本机回环监听，错误 Bearer、异库和只读会话替换分别返回 401、409、403，只读替换返回 `not_invoked`；没有查询 SDK，也没有触发撤销会话。
