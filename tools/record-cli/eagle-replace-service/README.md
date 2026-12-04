# Eagle 本机原件服务（Windows）

本插件按活动库授权，为配套 Resource Records CLI 读取和替换条目原件。索引发布、未决对账、恢复与展示由 CLI 负责。见[发布与恢复契约](../../../skills/resource-records/references/eagle-write.md)。

## 安装和升级

目标宿主为 Windows Eagle 4.0.0（build 20260401）。从同一源码快照取得完整插件目录、Resource Records CLI 与 skill。用 `manifest.json` 和 CLI 的 `--version` 核对配套版本 `0.3.0` 和 `0.2.28`，再用 `--help` 确认有 `--index-path` 及顶层 `sync`、`restore`。见 [CLI 构建与调用](../README.md#构建与调用)。

1. 升级前在旧面板停止服务，并确认可重新取得配套旧版。保留主 JSON、库数据、发布候选和回执。已有未决发布时，在获得同库读取会话后核对。见[发布对账规则](../../../skills/resource-records/references/eagle-write.md#显式发布与恢复)。
2. 已登记本机原件服务时，经授权原位更新整套文件，再在 Eagle 中重新加载。首次导入时，由操作者选定固定目录，例如 `E:/app/EaglePlugins/eagle-replace-service/`，其中 `manifest.json` 位于目录根。在 Eagle「插件 → 开发者选项 → 导入本地项目」选择该目录。若同一 manifest ID `ZRRXFIXEDSV01` 已登记为旧信箱插件，先经授权解除该登记，再导入本插件。见[旧信箱插件](../eagle-fixed-index-service/README.md)。
3. 打开「Eagle 本机原件服务」，确认面板显示停止。为目标库手动启动并核对库路径、权限及实际端口。连接验收从已授权的只读原件操作开始。

初次安装默认自动选端口。升级时，旧格式快照里保存的端口沿用为固定偏好，初始化清除旧会话。需要回退时，先停止服务，再从历史版本取得并恢复配套插件、CLI 和 skill，按旧版契约使用已停止的设置。重新授权时由插件生成会话凭据。

## 操作面板

1. 打开目标本地库，在面板选择只读或读写并手动启动。每次启动读写都须重新确认。停止时可选择自动端口或 `1`–`65535` 的固定端口。固定端口冲突时，选「改用自动」后重试。
2. 关窗隐藏面板，同库会话继续运行。从插件菜单重新打开可查看库、权限和实际端口。停止、切库或退出 Eagle 会撤销会话，切回原库后须手动启动。
3. SDK 尚未返回时，等待区显示替换条目 ID、它所属的库及等待时长。切库后等待区仍显示该次替换所属的原库。长时间无响应时，保留候选并按未决发布处置。见[发布对账规则](../../../skills/resource-records/references/eagle-write.md#显式发布与恢复)。

## 会话与传输

原子快照位于 `%LOCALAPPDATA%/resource-records/eagle-replace-http/settings.json`，字段为 `{port, portPreference, session}`。`portPreference` 为 `"auto"` 或 `1`–`65535` 的整数。仅在 `session` 有效时将 `port` 用作实际监听端口。停止状态的 `session` 为 `null`。运行时包含 `{id, token, libraryPath, mode}`，`id` 是小写 UUID v4，`token` 是 32 随机字节的 43 字符无填充 base64url，`mode` 为 `read` 或 `read-write`。凭据由插件和 CLI 自动处理，禁止输出、入库或放入参数和 URL。

快照及其直接父目录由当前 Windows 用户所有，使用仅含当前用户和 SYSTEM 显式 Allow ACE 的受保护 DACL。逐级拒绝重解析点。运行依赖系统 Windows PowerShell 5.1 和支持该权限模型的本地卷。同一 Windows 用户下的进程共享此权限边界。

1. CLI 直连 `127.0.0.1:<port>`，用 `GET /v1/session-proof` 挑战监听者。该 HTTP/1.1 请求带 `Connection: keep-alive` 和 `X-Resource-Records-Nonce`（32 随机字节的 64 位小写十六进制编码），请求中省略凭据、路径和正文。
2. 活动会话返回 `200`，正文为 64 字节小写十六进制 HMAC-SHA-256，以快照中 token 的 ASCII 字节为密钥，以 `resource-records-companion/v1:<port>:<nonce>` 为消息。响应使用 `text/plain`、固定 `Content-Length` 和 `Connection: keep-alive`。
3. CLI 验明证明并复核快照后，才在同一 TCP 连接发送 POST、Bearer 和路径。两个 POST 均要求精确 Host、有效 Bearer、省略 Origin、`Content-Type: application/json`（可加 `charset=utf-8`）和固定 `Content-Length`，正文上限 64 KiB。`libraryPath` 必须同时匹配会话库和当前活动库。规范化盘符与分隔符后，精确比较目录名拼写。

## 读原件：`POST /v1/original`

请求只接受 `libraryPath`、`itemId`。服务通过 SDK `getById()` 获取条目并核对 ID，接受有效结果省略 `isDeleted`。服务按 SDK 提供的路径访问原件，拒绝缩略图、元数据路径、链接和越界。无独立缩略图而以原件作预览的条目及零字节原件均可读。

成功返回 `application/octet-stream`、`Content-Length`、`Content-Disposition: attachment; filename*=UTF-8''…` 与 `Connection: close`。文件名取原件 basename。查无条目返回 `404`。已找到条目但原件打开失败时报 `original-open` 及原因。会话失效或传输错误会断开原件流。CLI 核对会话、长度及适用摘要后才发布缓存。

## 替换：`POST /v1/replace`

要求 `read-write` 会话。JSON 必填 `libraryPath`、`itemId`、`sourcePath`，可选 `expectedSha256`。替换源须为库外非空的本机普通文件，路径各级均须通过重解析点检查。`expectedSha256` 使用目标旧原件整文件 SHA-256 的 64 位小写十六进制编码。提供时从同一原件句柄流读一次，省略时跳过该读取。SDK 使用经验证的源路径，源文件须保持稳定直至结果确认或对账。旧值检查与 SDK 写入之间存在外部修改窗口。

替换准备从取得写占用后开始计时。条目查询、源文件验证和可选的旧摘要检查共用 6 秒预算。超时回 `500 not_invoked`，诊断代码 `PREPARATION_TIMEOUT`，迟到的准备结果失效。预算仅约束进入 SDK 之前的准备。已进入 SDK 时，即使客户端失联、停止服务或切库，调用仍可能完成，写占用跨会话保留至调用结束。

替换回执使用 `application/json`、固定 `Content-Length` 和 `Connection: close`。CLI 核对回执及会话后才确认发布。

| HTTP | JSON `status` | 含义 |
| --- | --- | --- |
| `200` | `applied` | 同一有效会话内 SDK 正常兑现为 `undefined`（目标构建）或布尔值 `true`。 |
| `4xx`、调用前 `5xx` | `not_invoked` | 在调用前拒绝。只读会话回 `403`，写占用或旧摘要冲突回 `409`，其中写占用含 `reason: "busy"`。空替换源回 `422`。 |
| `502` | `unknown` | SDK 已进入并抛错，或返回未约定值。 |

认证后的错误正文可带 `diagnostic`，包含 `stage`、`message` 和可选 `code`。查无条目用 `lookup`，写占用用 `write-gate`，替换异常用 `replace-sdk`。诊断过滤凭据、设置正文和控制字符，回执须符合 CLI 的 4096 字节上限。未认证请求只收到简短拒绝。升级 Eagle 时复核目标 SDK 的完成和异常语义。

## 隔离验证

在子仓根运行 `bun run test:eagle-companion`，使用临时目录、回环连接及合成 SDK 验证插件。Windows 设置权限需在支持 ACL、junction 的 Windows 临时卷上验证，其他平台会跳过。门禁可选 `eagle-companion` 和 `eagle-settings-acl` scope，测试覆盖以[测试证据账本](../../../docs/test-maintenance.md#测试证据账本)为准。

Eagle 安装、重新加载与真实库试用由消费项目经授权在本机验收，分别保留加载、连接及库操作证据。
