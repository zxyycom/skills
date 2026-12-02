# Eagle 固定索引写入（Windows）

本页供配置或停用写入的库维护者使用。日常查询[绑定 v2 固定索引](cli-operations.md#eagle-当前索引)；YAML 静态预检只读请求和原件，不绑定库。固定索引由插件替换；Eagle 条目展示由 CLI 调用 Eagle 内置 HTTP v2（Build 21+）处理。固定 v1 的备份、预演和发布走[显式迁移](cli-operations.md#eagle-固定索引迁移)，不走普通批次。

## Eagle 写入启用门槛

默认不启用。库维护方在获准的隔离库核对以下三项后，才能配置日常写入：

1. CLI 单向提交完整候选索引，插件每个请求至多执行一次替换；CLI 新进程按**同一固定条目 ID**读回完整内容，核对预期的整文件 SHA-256。
2. 固定索引刷新失败时，查询报错，原有好缓存保持不变。
3. 在独立隔离试验路径中，Eagle SDK 实际收到不存在的替换源并报失败；独立读端仍能按原 ID 取回旧索引，整文件 SHA-256 不变。CLI 预检拒绝不算 SDK 失败；这项验收不证明断电持久性。试验使用显式启用非默认 `eagle-maintenance-trial` 的构建和独立试验插件，不能用于真实库。操作见源码目录 `tools/record-cli/eagle-fixed-index-trial/README.md`；日用分发不启用试验传输。

上述三项只验固定索引。启用版本登记前，还要按[隔离示例](examples.md#eagle-隔离版本登记)核对确切版本、原件及 Eagle 条目；离线夹具与 API 回读不代替客户端实看。

## 绑定 Windows 后台伴随插件

1. 获准后，由库维护方核对活动库、逻辑库 ID 与已存在的合法固定索引条目 ID；为同一 Windows 用户准备一个私有、本机绝对路径的专用信箱，置于任何 Eagle 库之外。不要与不受信任的用户或进程共享信箱写权限。
2. 维护方在 `%LOCALAPPDATA%\resource-records\eagle-fixed-index-service.json` 独立填写以下 UTF-8 配置（替换占位值），然后用 Eagle 的开发插件加载功能选择同版插件目录（源码位置 `tools/record-cli/eagle-fixed-index-service`，`manifest.json` 的插件 ID 为 `ZRRXFIXEDSV01`）。确认插件已读取绑定；安装 skill 不会启用写入。更换绑定时用新的专用信箱并重新加载插件。

   ```json
   {
     "library": "D:/sandbox/approved-assets.library",
     "libraryId": "approved-assets",
     "itemId": "EXAMPLEFIXEDID",
     "mailbox": "D:/sandbox/private-eagle-mailbox"
   }
   ```

3. 仅在获准的 CLI 进程设置 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 和 `RESOURCE_RECORDS_EAGLE_SERVICE_DIR`，分别取配置的 `itemId` 和 `mailbox`。正式信箱与隔离试验模式互斥。业务批次按 [batch 应用契约](batch-requests.md#静态预检与应用)指定同一库和请求；v1 迁移则按[维护流程](cli-operations.md#eagle-固定索引迁移)绑定同一固定项和旧摘要。

## 写入、暂停与撤销

- **固定索引**：每次发布只提交一次替换，以同一固定 ID 读回的完整摘要为准。
- **Eagle 条目展示**：真实资料变更时，CLI 按已登记的媒体条目 ID 核对 Eagle 条目，用内置 HTTP v2 的 `POST /api/v2/item/update` 提交 `id`、`name`、`annotation`；再以 `GET /api/v2/item/get?id=<ID>` 独立读取同一条目，比对名称及完整条目注释。HTTP 成功响应和索引已发布都不证明展示已更新。仅修正名称使用[独立维护入口](cli-operations.md#显式维护恢复与旧归档)，不写条目注释或登记演进。
- **单一写方**：从预览到独立回读，保持同一活动库并暂停手工修改条目。读旧值、更新、回读是分开的操作，不是原子比较并交换（CAS）；发现意外旧值、目标不符或结果未知即停止。
- **未确认**：插件未开时，原件可能已导入。保留请求、原件及对象 ID，按[恢复与对账](batch-requests.md#恢复与对账)判断哪些项仍需登记；不要重放整批或复用信箱文件。
- **暂停或停用**：先停止提交并撤走本机绑定文件。持久停用时，在 Eagle 禁用插件，并清除 CLI 的服务目录变量；仅撤走绑定再还原相同配置不等于持久停用。已进入 SDK 的替换不能撤销，应独立回读。保留库中的素材和索引。
