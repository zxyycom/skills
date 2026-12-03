# Eagle 本机原件服务（Windows）

本插件按活动库提供两项能力：按条目 ID 读取原件、在读写会话中调用 `Item.replaceFile`。主索引、发布回执和条目展示由 [Resource Records CLI](../README.md#源码导航)负责。

打开面板，选择只读或读写，手动启动当前库；每次启动读写模式都须确认授权。默认静态端口 `41597`，仅在停止后可保存其他端口（1–65535）或切换模式。停止、切库或退出插件均撤销会话；切回原库也须重新启动。插件与[旧信箱插件](../eagle-fixed-index-service/README.md)共用 manifest ID，不可并装；加载或替换须另获授权。

## 会话与传输

- `%LOCALAPPDATA%/resource-records/eagle-replace-http/settings.json` 是原子快照。格式为 `{port, session}`，停止时 `session: null`。运行时 `session` 包含 `{id, token, libraryPath, mode}`，`mode` 为 `read` 或 `read-write`。`id` 为小写 UUID v4，`token` 为 32 随机字节的 43 字符无填充 base64url。快照包含凭据，避免输出、入库或写入参数和 URL。同用户进程共享该权限边界。
- 快照及其直接父目录使用受保护 DACL，owner 为当前 Windows 用户，仅当前用户和 SYSTEM 的显式 Allow ACE；逐级拒绝重解析点。依赖系统 Windows PowerShell 5.1 和支持该权限模型的本地卷。启动、保存或读取失败时不放宽权限。异常退出可能留下磁盘快照，但监听已不存在，面板重开不恢复旧会话。
- 两个 POST 均直连 `127.0.0.1:<port>`，不经代理或重定向；要求精确 Host、有效 Bearer、无 Origin、`Content-Type: application/json`（可加 `charset=utf-8`）、固定 `Content-Length` 且最多 64 KiB。`libraryPath` 必须同时匹配会话库和当前活动库；规范化盘符与分隔符后，目录名按会话快照拼写精确比较。

## 读原件：`POST /v1/original`

请求只接受 `libraryPath`、`itemId`。路径由 SDK 按 ID 提供，服务拒绝缩略图、元数据路径、链接和越界；无独立缩略图而以原件作预览的条目仍可读。

成功返回 `application/octet-stream`、`Content-Length`、`Content-Disposition: attachment; filename*=UTF-8''…` 与 `Connection: close`。文件名来自原件 basename，不是展示名。会话中途失效会断开流；客户端须核对会话、收到的长度及适用摘要后才发布缓存。

## 替换：`POST /v1/replace`

要求 `read-write` 会话。JSON 必填 `libraryPath`、`itemId`、`sourcePath`，可选 `expectedSha256`。源文件须为库外本机普通文件，所有路径组件均不得经过重解析点。`expectedSha256` 是目标旧原件 SHA-256 的 64 个小写十六进制字符。提供时从同一打开的原件句柄流读一次，省略时不读旧原件。SDK 使用经验证的源路径；调用方须使源文件保持稳定，直至结果确认或完成对账。旧值检查与 SDK 写入之间存在外部修改窗口。

替换回执使用 `application/json`、固定 `Content-Length` 和 `Connection: close`。

| HTTP | JSON | 含义 |
| --- | --- | --- |
| 200 | `{"status":"applied"}` | 稳定会话中 SDK 返回严格布尔值 `true`。 |
| 4xx | `{"status":"not_invoked"}` | 请求在进入 SDK 前被拒绝。只读会话返回 403。 |
| 409 | `{"status":"not_invoked","reason":"busy"}` | 已有替换在途，当前请求未进入 SDK。 |
| 502 | `{"status":"unknown"}` | SDK 已进入并抛错或返回其他值。 |

撤销会话会断开连接。已经进入 SDK 的调用仍可结束，期间其他替换请求会收到 `busy`。客户端在发送前后核对快照，已发送后若断连、响应无效或快照变化，则保留候选与回执，按同库同 ID 独立读取原件对账。匹配摘要只确认当前原件字节。未知结果不得自动重放。

## 隔离验证

从子仓根运行 `node --test tools/record-cli/tests/fixtures/eagle-original-service.test.cjs tools/record-cli/tests/fixtures/eagle-write-service.test.cjs`。测试用[合成 SDK](../tests/fixtures/eagle-original-sdk.cjs)提供隔离库、切库事件、授权对话框和替换结果，与面板共用会话控制器。Windows 测试环境须允许临时目录中的 ACL 设置、重解析点夹具和 loopback 监听；测试不读取用户实际插件配置。

此测试覆盖本机 loopback 和 SDK 替身，不证明真实 Eagle 已加载插件或真实库读写成功。
