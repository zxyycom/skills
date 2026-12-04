### Case RESOURCE-EAGLE-HTTP-PLUGIN-001: 原件服务在 SDK 前校验凭据、绑定库和只读模式

Tests:
- `test:acf166436e61c64392e5a95c24f0a7a8325a3fdcfbdada36f7d87a4cf92f451f`

Tags:
- `resource-records`

Contract:
- 原件服务按会话凭据与绑定库授权，只读会话不授予替换权限；拒绝这些请求不撤销有效会话。

Proves:
- 用系统分配的端口启动回环插件。错误 Bearer 得到 401 和无诊断的拒绝，异库得到 409，只读会话替换得到 403 `not_invoked` 及 `session` 阶段的 `READ_ONLY` 诊断。三个请求均未查询 SDK 或触发会话撤销。
