# Eagle 本机原件服务（Windows）

本插件为同版 Resource Records CLI 提供绑定活动库的原件读取和固定副本替换会话。调用者按[副本契约](../../../skills/resource-records/references/eagle-write.md)选择提交、确认、展示或恢复；[原件导入](../../../skills/resource-records/references/batch-requests.md#eagle-原件导入)由 `batch` 经 Eagle 官方 MCP Server 处理。设置文件、连接与端点见[本机原件服务协议](protocol.md)。

## 安装和升级

目标宿主为 Windows Eagle 4.0.0（build 20260401）。插件通过 `%ProgramFiles%\PowerShell\7\pwsh.exe` 核验本机路径和会话文件权限。

取得同一源码快照的完整插件目录、Resource Records CLI 与 skill。核对安装目录的 `manifest.json` 与该快照的插件清单，核对 CLI `--version` 与该快照的 Cargo package `version`。见[插件清单](manifest.json)和 [CLI 版本源](../Cargo.toml)。

1. 成套升级插件、CLI 与 skill。升级前确认可恢复完整旧版，保留主 JSON、库数据、发布候选与回执；有未决提交时先按[对账流程](../../../skills/resource-records/references/eagle-write.md#核对未决提交)核对，再经授权停止原会话。
2. 首次安装时，选定包含 `manifest.json` 的固定目录，经 Eagle「插件 → 开发者选项 → 导入本地项目」导入。已登记到目标目录时，经授权原位更新整套文件并重新加载。同一插件 ID `ZRRXFIXEDSV01` 若登记在其他目录，先经授权解除该登记，再导入目标目录。
3. 打开「Eagle 本机原件服务」，确认加载后处于停止状态。按本次授权在目标库启动会话，用 CLI 读取一份已知原件来核对连接。只读和读写会话均可完成这项检查。

回退时先获准停止服务，再成套恢复已核对的插件、CLI 和 skill，按该版本说明重新加载和授权。

## 操作面板

1. 打开目标本地库。首次安装默认「自动分配」端口。服务停止时可以选固定端口（`1`–`65535`），改动后点「保存端口偏好」。固定端口冲突时，点「改用自动」保存自动分配，再启动。
2. 选择本次所需权限，点「启动当前库」。取件和确认可用「只读」；提交替换用「读写」，每次启动读写均须在对话框核对库路径并点「授权并启动」。服务运行后核对会话绑定库、权限和本机端口。只读会话只限定本插件，更新展示仍须另外获得 Eagle 原生写入授权。
3. 关闭面板后，同库会话继续运行。通过插件菜单重开面板查看会话或点「停止服务」。切库或退出 Eagle 也会撤销会话。再次使用时手动启动。

### 在途替换与异常

「正在等待 Eagle 返回」显示正在执行替换的库、条目及等待时长。插件发起 SDK 后立即返回受理，该回执不报告异步结果。等待期间新的替换请求和对同库同条目原件的读取均可能返回 `BUSY`。切库或停止服务会撤销会话，但已发起的 SDK 调用仍可能完成。

「最近的替换异常」显示本次插件加载以来最近一次 SDK 异常的时间、库、条目及去敏诊断，也包括受理后的异步失败。出现异常或持续无响应时，保留候选及回执，按[未决提交对账](../../../skills/resource-records/references/eagle-write.md#核对未决提交)核对；需要重启时由操作者确认处理。

## 隔离验证

在子仓根运行 `bun run test:eagle-companion`，使用临时目录、回环连接及合成 SDK 验证插件。Windows 设置权限需在支持 ACL、junction 的 Windows 临时卷上验证，其他平台会跳过。门禁可选 `eagle-companion` 和 `eagle-settings-acl` scope，测试覆盖以[测试证据账本](../../../docs/test-maintenance.md#测试证据账本)为准。

Eagle 安装、重新加载与真实库试用由消费项目经授权在本机验收，分别保留加载、连接及库操作证据。
