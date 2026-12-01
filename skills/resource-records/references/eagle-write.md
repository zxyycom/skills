# Eagle 固定索引写入（Windows）

本页供配置或停用写入的库维护者使用。日常查询只需[绑定固定索引](cli-operations.md#eagle-当前索引)；YAML 静态预检只读请求和原件。CLI 和固定索引伴随插件须配套更新。

## Eagle 写入启用门槛

默认不启用。库维护方在获准的隔离库核对以下三项后，才能配置日常写入：

1. 同版 CLI 与后台插件替换完整索引后，新进程按**同一 ID**读到预期的整文件 SHA-256。
2. 固定索引刷新失败时，查询报错，原有好缓存保持不变。
3. 在独立隔离试验路径中，Eagle SDK 实际收到不存在的替换源并报失败；独立读端仍能按原 ID 取回旧索引，整文件 SHA-256 不变。CLI 预检拒绝不算 SDK 失败；这项验收不证明断电持久性。普通服务不接受路径或缺源注入。手工试验请加载与 CLI 配套的试验插件；请求发布后须在 120 秒内执行。

## 绑定 Windows 后台伴随插件

1. 获准后，由库维护方核对活动库、逻辑库 ID 与已存在的合法固定索引条目 ID；为同一 Windows 用户准备一个私有、本机绝对路径的专用信箱，置于任何 Eagle 库之外。不要与不受信任的用户或进程共享信箱写权限。
2. 维护方在 `%LOCALAPPDATA%\resource-records\eagle-fixed-index-service.json` 独立填写以下 UTF-8 配置（替换占位值），然后用 Eagle 的开发插件加载功能选择同版插件目录（源码位置 `tools/record-cli/eagle-fixed-index-service`，`manifest.json` 的插件 ID 为 `ZRRXFIXEDSV01`）。确认后台服务已读取绑定；安装 skill 本身不会启用服务。更换绑定时用新的专用信箱并重新加载服务。

   ```json
   {
     "library": "D:/sandbox/approved-assets.library",
     "libraryId": "approved-assets",
     "itemId": "EXAMPLEFIXEDID",
     "mailbox": "D:/sandbox/private-eagle-mailbox"
   }
   ```

3. 仅在获准的 CLI 进程设置 `RESOURCE_RECORDS_EAGLE_FIXED_INDEX_ID` 和 `RESOURCE_RECORDS_EAGLE_SERVICE_DIR`，分别取配置的 `itemId` 和 `mailbox`。普通服务与隔离试验互斥。按 [batch 应用契约](batch-requests.md#静态预检与应用)指定同一库和请求。

## 写入、暂停与撤销

- **执行**：从调用前到独立回读完成，保持同一活动库和单一写方。活动库检查和导入是两个操作；期间切库或并行编辑可能改变目标。CLI 每次换版只提交一次，以同一固定 ID 读回的完整摘要判断索引是否已发布。
- **未确认**：插件未开时，原件可能已导入。保留请求、原件及对象 ID，按[恢复与对账](batch-requests.md#恢复与对账)判断哪些项仍需登记；不要重放整批或复用信箱文件。
- **暂停或停用**：先停止提交并撤走本机绑定文件。驻留插件可在恢复相同配置字节后继续接单；持久停用时，在 Eagle 禁用插件，并清除 CLI 的服务目录变量。已进入 SDK 的替换不能撤销，应独立回读。保留库中的素材和索引。
