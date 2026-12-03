# Eagle 本机文件替换服务（Windows）

本插件只提供通用文件替换，不理解资源索引。只监听 `127.0.0.1:41597`，无 token 查询；与 Eagle 及调用方属于同一用户信任域，不应转发到公网。运行前需显式向启动 Eagle 的进程和调用方设置同一个 `EAGLE_REPLACE_TOKEN`：至少 32 个 URL-safe ASCII 字符（字母、数字、`_`、`-`）。不要写入仓库或日志。缺失或无效时插件不启动。关闭插件或退出 Eagle 即停止监听；修改 token 后需重启 Eagle/插件并同步调用方进程环境。

例如，在启动 Eagle 的 PowerShell 进程中安全地交互输入既有随机 token，再从该进程启动 Eagle；路径替换为本机安装位置。调用方须在自己的进程中以同样方式输入同一 token，环境变量不会自动跨已有进程传播：

```powershell
$secure = Read-Host '输入已有随机 token' -AsSecureString
$env:EAGLE_REPLACE_TOKEN = [System.Net.NetworkCredential]::new('', $secure).Password
Start-Process -FilePath 'C:\Program Files\Eagle\Eagle.exe'
# 在另一个调用方 PowerShell 也设置同一环境变量，不要输出它。
```

向实际活动库和外部本地普通文件发送一次请求（先确认替换已获授权）：

```powershell
$body = @{ library = 'D:\example.library'; itemId = 'ITEM_ID'; filePath = 'D:\incoming\new.png' } | ConvertTo-Json -Compress
Invoke-RestMethod -Method Post -Uri 'http://127.0.0.1:41597/replace-file' -Headers @{ Authorization = "Bearer $env:EAGLE_REPLACE_TOKEN" } -ContentType 'application/json' -Body ([System.Text.Encoding]::UTF8.GetBytes($body))
```

将上述库路径、条目 ID 和源文件路径替换为实际值。可选字段 `expectedSha256` 须填写当前旧原件的 64 位小写 SHA-256；提供时服务流式核对，摘要不匹配则拒绝调用 SDK。请求上限 8192 字节，拒绝浏览器 Origin、非本地盘、库内或非普通源文件；并发写入直接拒绝。`200 {"status":"replaced"}` 仅表示 SDK 返回 `true`；`202 {"status":"unconfirmed"}` 包括 SDK 返回 `undefined`、其他非 true 值或 SDK 调用异常，必须由调用方按目标条目独立回读对账。4xx 表示未进入 SDK；网络中断或响应丢失不能据此判定结果，禁止自动重试。响应 JSON 带 Content-Length。不创建媒体副本、持久请求或审计记录。

本目录是源码插件；安装、真实 Eagle 加载和真实库替换须另行授权和验收。替换服务不负责跨进程锁或比较并交换：旧摘要检查与 SDK 写入之间仍存在竞争窗口，调用方须自行协调写入并核对结果。
