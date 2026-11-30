# Eagle 固定索引伴随插件（Windows）

首次加载、库绑定、停用和操作限制见[同版 CLI 契约](../../../skills/resource-records/references/cli-operations.md#绑定-windows-后台伴随插件)。本目录的[独立 manifest](manifest.json)采用 Eagle [后台服务模式](https://developer.eagle.cool/plugin-api/get-started/plugin-types/service)，替换仅用官方的 [`getById` 和 `Item.replaceFile`](https://developer.eagle.cool/plugin-api/api/item)。不加载或改用单次试验插件；既不直接写 `.library`，也不开放网络监听、任意路径或缺源注入。

## 信箱协议 v1

- Windows 同一用户的私有本机目录是 IPC 信任边界。插件独立读取当前用户的绑定配置，限定唯一物理库、逻辑库 ID 和固定索引条目 ID；请求不能授权自己。配置被移除或改动后，原进程不再接新作业，须重新加载才能采用新绑定。
- CLI 每次在信箱新建一个临时作业目录。先写 `fixed-index.json`（仅替换作业需要），再原子发布 `request.json`，最后用信箱根目录的临时 `wake-*` 文件唤醒已监听的服务。插件启动时扫一次，不在空闲时轮询。根目录通知丢失时 CLI 超时，不重发。
- `probe` 在导入前验证活跃库、同一 ID 的当前完整摘要和可调用的 SDK；`ready` 只是无库写入的探测成功回执，没有应答则不导入。`replace` 另验新文件完整摘要、原始 payload SHA-256、目标库及 ID、父修订和 seed 连续性，只把验证后的私有副本交给 SDK。调用前重查活动库和绑定，正在等待 SDK 的调用不再接下一个作业。
- 每个作业最多认领一次，回执只表示准备失败或 SDK 已返回／抛错；成功只由 CLI 按同一个 ID 回读的**完整修订及对象**证明。探测和替换最多分别等 8 秒、30 秒；超时之后不能撤回已经发出的 SDK。失去回执也不重发。信箱不承担恢复、重放或审计。不再有效的临时文件或 SDK 未知结果不能作为新批的依据。

本机离线测试通过同一个目录协议把 Rust 与 Node 连接到可暂停的 Eagle 替身；无真实 Eagle 或安装副本。运行入口：`cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion`。
