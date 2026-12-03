# 历史资料：固定索引隔离试验

本目录保存历史 Windows 试验窗口，用于验证 SDK 收到不存在的替换源后，同一固定条目能否读回原有字节。以下流程属于子仓 `16399204` 的试验构建：该版本的 `eagle-maintenance-trial` 同时提供历史诊断和试验信箱。它不是日用写入授权。

**当前源码**只保留相应历史诊断，公开 CLI 拒绝旧试验信箱配置。验证当前读写行为用[本机原件服务的隔离测试](../eagle-replace-service/README.md#隔离验证)，不设置以下历史试验变量。

## SDK 真缺源交接边界

仅在**另获授权的隔离库试验**中，使用启用上述 feature 的同版程序及本目录试验插件；确认 Windows 活动库为获准的 `test.library`，库 ID 为 `fixed-index-trial`。试验会创建和替换隔离试件，不适用于真实库。

- 以下命令均使用 `resource-records --adapter eagle --library "<test.library 的绝对路径>" --library-id fixed-index-trial` 前缀。设置 `RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY` 为同一路径；尚未绑定固定 ID 时，`maintenance initialize-index --apply` 创建空 v2 试件，保留回执的 `itemId`、`trialSeedTag` 和整文件 `revision`。回执丢失时先按输出的 seed 标签核对，不重复创建。
- 后续进程将回执的 ID 和标签分别绑定到 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 和 `RESOURCE_RECORDS_EAGLE_TRIAL_SEED_TAG`，并设置 `RESOURCE_RECORDS_EAGLE_TRIAL_MISSING_SOURCE=1`。试验传输与正式服务信箱互斥。
- 复制历史包的 `examples/eagle-first-auto.yaml`，仅将 `library_id` 改为 `fixed-index-trial`，按同版 `references/examples.md` 在库外准备合成原件。执行 `batch --request-file "<试验 YAML>" --apply --json`。从空 seed 首次领号时，旧 CLI 先替换固定索引以发布导入预约（`pendingImports`），确认后才导入原件；若替换实际生效，登记可能继续，不能把请求当成无副作用的探测。空 v2 seed 不走迁移。
- CLI 打印一次性请求路径后，在 120 秒内将该路径、同一库路径及初始化回执的 ID、seed 填入试验插件窗口，提交一次。插件验证候选及旧摘要后，才向 SDK 传入故意不存在的来源；预检拒绝不算 SDK 缺源失败。SDK 返回或回执丢失后，以新进程使用同一绑定执行 `maintenance initialize-index`（不加 `--apply`），比对回读的 ID 和整文件 `revision`。结果未知时停写，不自动重试。

复核这版试验时，在上述历史源码的仓库根目录运行：

```sh
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --features eagle-maintenance-trial resource_records::eagle::tests::current
```

测试使用 fixture，不代表真实 Eagle 客户端、插件安装或发行版验收。
