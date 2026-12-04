# Eagle 本机原件服务协议

本文用于维护配套插件与 CLI 间的 Windows 设置、会话和 HTTP 契约。面板操作与升级见[插件说明](README.md)，发布、恢复及未知结果处置见[CLI 契约](../../../skills/resource-records/references/eagle-write.md)。

## 设置快照

插件原子更新 `%LOCALAPPDATA%/resource-records/eagle-replace-http/settings.json`，CLI 通过该快照发现会话。

| 字段 | 格式与用途 |
| --- | --- |
| `portPreference` | `"auto"` 或 `1`–`65535` 的整数。兼容读取缺此字段的旧快照，插件按其中 `port` 恢复固定端口偏好。 |
| `port` | `1`–`65535` 的整数，仅在会话有效时代表实际监听端口。 |
| `session` | 停止时为 `null`，运行时为 `{id, token, libraryPath, mode}`。`id` 为小写 UUID v4，`token` 为 32 随机字节编码成的 43 字符无填充 base64url，`mode` 为 `read` 或 `read-write`，`libraryPath` 绑定活动库。 |

插件初始化时撤销快照中的旧会话，新的监听和凭据由面板手动启动产生。凭据仅由插件和 CLI 自动处理，禁止输出、入库或写入参数和 URL。

快照及其直接父目录由当前 Windows 用户所有，使用仅含当前用户和 SYSTEM 显式 Allow ACE 的受保护 DACL。逐级拒绝重解析点。同一 Windows 用户下的进程共享此权限边界。插件依赖系统 Windows PowerShell 5.1 和支持该权限模型的本地卷。

## 监听者证明与请求约束

1. CLI 直连 `127.0.0.1:<port>`，发送 HTTP/1.1 `GET /v1/session-proof`。请求带精确 `Host`、`Connection: keep-alive` 和 `X-Resource-Records-Nonce`（32 随机字节，编码为 64 个小写十六进制字符）。省略 `Origin`、`Authorization`、`Content-Length`、`Transfer-Encoding`、库路径和正文。
2. 活动会话返回 `200`，正文为 HMAC-SHA-256 的 64 字节小写十六进制编码，以快照中 `token` 的 ASCII 字节为密钥，以 `resource-records-companion/v1:<port>:<nonce>` 为消息。响应使用 `text/plain`、固定 `Content-Length` 和 `Connection: keep-alive`。
3. CLI 验明证明并复核快照后，在同一 TCP 连接发送 POST、Bearer 和路径。两种 POST 均要求各一个 `Host`（精确匹配监听地址）、`Authorization`（有效 Bearer）、`Content-Type: application/json`（可加 `charset=utf-8`）及固定 `Content-Length`。UTF-8 JSON 正文上限 64 KiB。省略 `Origin` 和 `Transfer-Encoding`。`libraryPath` 必须同时匹配会话库和当前活动库，规范化盘符与分隔符后精确比较目录名拼写。

## 读取原件 `POST /v1/original`

请求只接受 `libraryPath`、`itemId`。SDK `getById()` 返回的 ID 须与请求一致，`isDeleted` 可为 `false` 或省略。服务仅打开库内 SDK 提供的原件路径，拒绝缩略图、元数据和链接。以原件作为预览的条目（无独立缩略图）及零字节原件均可读。

成功返回 `200`、`application/octet-stream`、`Content-Length`、`Content-Disposition: attachment; filename*=UTF-8''…` 与 `Connection: close`。文件名取原件 basename。查无条目返回 `404`，诊断阶段为 `lookup`。原件无法打开时，诊断阶段为 `original-open`。同库同条目的替换已进入 SDK 时，读取回 `409 rejected`，诊断阶段为 `original-open`，代码为 `BUSY`。会话失效或传输错误会断开原件流，CLI 在验证会话、完整长度及适用摘要后发布缓存。

## 替换原件 `POST /v2/replace`

请求要求 `read-write` 会话。JSON 必填 `libraryPath`、`itemId`、`sourcePath`，可选 `expectedSha256`。替换源须为 Eagle 库外非空的本机普通文件，路径各级均须通过重解析点检查。提供 `expectedSha256` 时，服务从同一打开的原件句柄流读一次，比较旧原件整文件 SHA-256（64 个小写十六进制字符）。SDK 使用经验证的源路径，源文件须保持稳定直至结果确认或对账。旧值检查和 SDK 写入之间仍可能发生外部修改。

每个插件实例同一时间只处理一项替换，写占用从准备开始，持有至 SDK 调用结束。取得占用后，条目查询、源文件验证及可选的旧摘要检查共用 6 秒预算。超时回 `500 not_invoked`，诊断代码为 `PREPARATION_TIMEOUT`，迟到的准备结果失效。客户端断开时取消未完成的准备。

已有替换占用，或同库同条目已在读取原件，均在发起 SDK 前返回 `409 not_invoked`，带 `reason: "busy"` 和 `diagnostic.code: "BUSY"`。SDK 调用发起后可跨客户端断开或会话撤销继续，源文件句柄随写占用一并保留至 SDK 调用结束。

替换回执使用 `application/json`、固定 `Content-Length` 和 `Connection: close`。CLI 核对完整回执及会话后记录提交状态。版本不配套时，已认证的旧 `/v1/replace` 调用返回 `409 not_invoked`、`PROTOCOL_MISMATCH`；未提供 `/v2/replace` 的旧插件返回 `404 rejected`。此时成套升级，保持库与未决工作态不变。

| HTTP | JSON `status` | 含义 |
| --- | --- | --- |
| `202` | `submitted` | 已调用 `replaceFile` 且调用未同步抛错。回执在等待 SDK 结果之前送出。 |
| `4xx`、调用前 `5xx` | `not_invoked` | 进入 SDK 前拒绝。只读回 `403`，占用或旧摘要冲突回 `409`，空替换源回 `422`。CLI 对 `5xx` 还要求调用前阶段的诊断。 |
| `502` | `unknown` | SDK 已进入并同步抛错。 |

SDK 同步抛错、异步拒绝或返回 `undefined`、`true` 以外的值时，面板显示去敏诊断。已发出的 `202 submitted` 回执不会被异步异常更改。固定副本确认以[独立读回的整文件摘要](../../../skills/resource-records/references/eagle-write.md#显式发布与恢复)为准。

## 错误反馈

认证后的错误可附 `diagnostic`，含 `stage`、`message` 与可选 `code`。原件读取可报告 `request`、`session`、`lookup`、`original-open`。替换可报告 `request`、`session`、`lookup`、`write-gate`、`replace-source`、`replace-precondition`、`replace-sdk`。诊断过滤凭据、设置正文与控制字符，CLI 接受至多 4096 字节的 JSON 诊断或回执正文。未认证请求只收到简短拒绝。
