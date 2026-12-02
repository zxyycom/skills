# 固定索引隔离试验

此目录是独立的试验窗口，不是日用固定索引服务插件。日用构建不启用试验传输，也不通过初始化检查读取历史指针；配置试验环境变量会明确报错。

仅为离线测试或已明确授权的隔离试验构建 `record-cli` 时，可显式启用非生产 feature `eagle-maintenance-trial`。该 feature 同时开放历史索引只读诊断与试验传输，不改变旧指针禁止发布的规则。试验传输仍须在 Windows 上显式绑定 `test.library` 和库 ID `fixed-index-trial`，不得用于真实库。正式固定索引服务不需要此 feature。

## SDK 真缺源交接边界

仅在**另获授权的隔离库试验**中，使用启用上述 feature 的同版程序及本目录试验插件；确认 Windows 活动库为获准的 `test.library`，库 ID 为 `fixed-index-trial`。试验会创建和替换隔离试件，不适用于真实库。

- 以下命令均使用 `resource-records --adapter eagle --library "<test.library 的绝对路径>" --library-id fixed-index-trial` 前缀。设置 `RESOURCE_RECORDS_EAGLE_TRIAL_LIBRARY` 为同一路径；尚未绑定固定 ID 时，`maintenance initialize-index --apply` 创建空 v2 试件，保留回执的 `itemId`、`trialSeedTag` 和整文件 `revision`。回执丢失时先按输出的 seed 标签核对，不重复创建。
- 后续进程将回执的 ID 和标签分别绑定到 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 和 `RESOURCE_RECORDS_EAGLE_TRIAL_SEED_TAG`，并设置 `RESOURCE_RECORDS_EAGLE_TRIAL_MISSING_SOURCE=1`。试验传输与正式服务信箱互斥。
- 复制[首次领号 YAML](../../../skills/resource-records/examples/eagle-first-auto.yaml)，仅将 `library_id` 改为 `fixed-index-trial`，按[隔离示例](../../../skills/resource-records/references/examples.md#eagle-隔离版本登记)在库外准备对应合成原件。执行 `batch --request-file "<试验 YAML>" --apply --json`。目标是验证 SDK 拒绝缺源替换时原索引是否保全：从空 seed 首次领号时，CLI 先替换固定索引以发布导入预约（`pendingImports`），确认后才导入原件；若替换实际生效，登记可能继续，不能把这条请求当成无副作用的探测。空 v2 seed 不走迁移。
- CLI 打印一次性请求路径后，在 120 秒内将该路径、同一库路径及初始化回执的 ID、seed 填入试验插件窗口，提交一次。插件验证候选及旧摘要后，才向 SDK 传入故意不存在的来源；预检拒绝不算 SDK 缺源失败。SDK 返回或回执丢失后，以新进程使用同一绑定执行 `maintenance initialize-index`（不加 `--apply`），比对回读的 ID 和整文件 `revision`。结果未知时停写，不自动重试。

定向测试可在仓库根目录运行：

```sh
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --features eagle-maintenance-trial resource_records::eagle::tests::current
```

测试使用 fixture，不代表真实 Eagle 客户端、插件安装或发行版验收。
