### Case RESOURCE-EAGLE-HTTP-PLUGIN-001: 原件服务在 SDK 前校验会话与替换协议

Tests:
- `test:38803e32e261cc37462c8d8eb2faaf1dbd1f5d87be019e294626bdf398bfd1ab`
- `test:acf166436e61c64392e5a95c24f0a7a8325a3fdcfbdada36f7d87a4cf92f451f`

Tags:
- `resource-records`

Contract:
- 原件服务按会话凭据与绑定库授权，只读会话不授予替换权限。替换只接受提交协议 v2，旧 v1 替换路由必须在进入 SDK 前拒绝。

Proves:
- 用系统分配的端口启动回环插件。错误 Bearer 得到 401 和无诊断的拒绝，异库得到 409，只读会话替换得到 403 `not_invoked` 及 `session` 阶段的 `READ_ONLY` 诊断。三个请求均未查询 SDK 或触发会话撤销。
- 有效读写会话向旧 `/v1/replace` 提供完整请求时，收到 409 `not_invoked` 和 `PROTOCOL_MISMATCH`，合成 SDK 未查询条目。
