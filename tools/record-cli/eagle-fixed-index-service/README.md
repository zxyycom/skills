# Eagle 固定索引伴随插件（Windows）

本插件只为同版 Resource Records CLI 替换一个已绑定的 Eagle 固定索引条目。CLI 仍通过 Eagle 官方本机接口查询、导入和回读。启用、绑定及停用按 [CLI 契约](../../../skills/resource-records/references/cli-operations.md#eagle-写入启用门槛)操作；普通读端无需本插件。

[插件 manifest](manifest.json)使用 Eagle [后台服务模式](https://developer.eagle.cool/plugin-api/get-started/plugin-types/service)。只通过官方 [`getById` 和 `Item.replaceFile`](https://developer.eagle.cool/plugin-api/api/item)替换固定 ID 的原件；信箱不接受任意路径或隔离试验用的缺源注入。

## 信箱协议 v1

- Windows 同一用户的私有本机目录是 IPC 信任边界。插件独立读取本机配置，限定唯一物理库、逻辑库 ID 和固定索引条目 ID；请求只能匹配已加载的绑定。绑定文件被移除或字节变化会阻止调用 SDK；采用新绑定须重新加载。
- CLI 每次在信箱新建一个临时作业目录。先写 `fixed-index.json`（仅替换作业需要），再原子发布 `request.json`，最后用信箱根目录的临时 `wake-*` 文件唤醒已监听的服务。插件启动时扫一次，不在空闲时轮询。根目录通知丢失时 CLI 超时，不重发。
- `probe` 在导入前验证活跃库、同一 ID 的当前完整摘要和可调用的 SDK；`ready` 只是无库写入的探测成功回执，没有应答则不导入。`replace` 另验新文件完整摘要、原始 payload SHA-256、目标库及 ID、父修订和 seed 连续性，只把验证后的私有副本交给 SDK。调用前重查活动库和绑定，正在等待 SDK 的调用不再接下一个作业。
- 每个作业最多认领一次。探测回执只证明已就绪；替换回执说明拒绝或 SDK 返回／抛错。库内结果由 CLI 按同一 ID 回读完整索引，并按操作核对涉及对象。探测与替换分别最多等 8 秒和 30 秒；超时无法撤回已送出的 SDK 调用。丢失回执时按 [YAML 对账契约](../../../skills/resource-records/references/batch-requests.md#恢复与对账)只读核实，不重发或重用信箱文件。

本机离线测试通过同一个目录协议把 Rust 与 Node 连接到可暂停的 Eagle 替身；无真实 Eagle 或安装副本。运行入口：`cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion`。
