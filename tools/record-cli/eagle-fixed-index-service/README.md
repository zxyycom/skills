# Eagle 固定索引伴随插件（Windows）

本插件为同版 Resource Records CLI 提供两种独立的受限写入：`replace` 只替换唯一绑定的固定索引；`sync-display` 只按该索引已发布的计划同步一张直接绑定的媒体卡。后者只保存展示名与受管备注，不替换媒体原件，也不编辑标签或文件夹。查询、原件导入和写后回读由 CLI 走 Eagle 官方本机接口；普通查询和只读预览不需要本插件。

[插件 manifest](manifest.json)使用 Eagle [后台服务模式](https://developer.eagle.cool/plugin-api/get-started/plugin-types/service)。两种写入分别使用官方 [Item API](https://developer.eagle.cool/plugin-api/api/item) 的 `replaceFile()` 和 `save()`。启用、绑定及停用见同版资源包 `references/cli-operations.md` 的「绑定 Windows 后台伴随插件」；不要手工投递信箱作业。

## 信箱协议 v1

- Windows 同一用户的私有本机目录是 IPC 信任边界。插件独立读取本机配置，限定唯一物理库、逻辑库 ID 和固定索引条目 ID；请求只能匹配已加载的绑定。绑定文件被移除或字节变化会阻止调用 SDK；采用新绑定须重新加载。
- CLI 每次在信箱新建临时作业目录。替换先写 `fixed-index.json`，同步展示先写 `managed-display.json`，探测不交这两份文件。原子发布 `request.json` 后，用根目录的临时 `wake-*` 文件唤醒服务。插件启动时扫一次，不在空闲时轮询。
- `probe-v2` 在导入前验证活跃库、固定 ID 的当前完整摘要及索引替换接口。`ready` 不证明展示已同步；无有效应答则不导入。`replace` 另验新文件完整摘要、原始 payload SHA-256、目标库及 ID、父修订和 seed 连续性，只把验证后的私有副本交给 SDK。不接受任意文件路径或缺源注入。
- 每个作业最多认领一次；探测最多等 8 秒，两种写入各最多等 30 秒。超时无法撤回已送出的 SDK 调用。CLI 按同一固定 ID 回读索引，按媒体 ID 回读展示。丢失回执先按同版资源包 `references/batch-requests.md` 的「恢复与对账」核实库内结果，不重用信箱文件。

### 受管展示（业务索引 v2）

固定信封仍为 v1。替换只允许业务索引 v1→v1、v1→v2、v2→v2。旧插件不支持 `probe-v2`，新插件只在业务索引 v1 上接受旧 `probe`；不要用旧写端接管已发布 v2 的库。

`sync-display` 的请求仍绑定固定 ID，`prior` 是当前固定信封的完整摘要，`next` 是单独的 `managed-display.json` 的摘要。该文件必须与当前索引 `cardPlans[媒体ID]` 相同，且索引中的原件绑定必须与计划吻合；不接受条目路径、任意属性或替换源。插件逐 ID 核对受管标记、登记键、逻辑库、原始引用和 SHA-256，只读校验原件。保存前重查固定修订、当前活动库、配置和卡片旧值；已为目标值则不写。只给 SDK 条目赋 `name` 和 `annotation` 并调用 `save()`，不变更标签、目录或原件字节。CLI 按原 ID 单独回读，不用 SDK 回执推定结果。

计划中保存旧名和原备注全文供精确比对。已识别的登记备注保留形成时的身份、原文件名和可选请求摘要，仅更新 `versions`。历史备注缺少 `filename` 而索引已登记文件名时，CLI 与插件分别从库内验真原件路径核对完整文件名（含扩展名）和 SHA-256，不用卡片显示名补证，也不向旧备注补写字段。未知备注、非受管卡、检测到的手工修改、过时计划和原件摘要不符均不覆盖。单卡目标备注的工具上限为 UTF-8 256 KiB，标题不超过 255 个 UTF-16 码元。

插件在最后一次取卡**之前**完成异步绑定检查。拿到最新条目后，比对旧展示并调用 `save()` 之间不再等待其他操作。这不是 SDK 原子 CAS：外部客户端仍可能与 SDK 保存同时修改条目。CLI 独立回读；未知结果只对账，不重发旧信箱作业。

源码验收：从子仓根运行 `cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion`。它通过该协议连接 Rust 与 Eagle SDK 替身，不证明真实客户端已加载插件或展示正确。
