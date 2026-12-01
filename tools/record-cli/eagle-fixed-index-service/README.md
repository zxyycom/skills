# Eagle 固定索引伴随插件（Windows）

插件只为同版 Resource Records CLI 替换已绑定库中的一个固定索引条目。查询、导入、组织完整索引、续登记和最终验真均由 CLI 负责。启用与撤销见 [CLI 契约](../../../skills/resource-records/references/cli-operations.md#eagle-写入启用门槛)；读库不需要本插件。

## 单向替换

- 同一用户的私有本机信箱只供一个写方使用。CLI 把完整候选索引写入独占输入目录，最后在信箱根原子发布一个 `rr-set-*.request`，标明绑定库、固定条目和新旧摘要。没有写前探测、单独唤醒文件或插件回执；新旧协议不互通，CLI 和插件应一起更新。
- 插件只监听新请求，不在启动时扫描遗留任务。它从独立配置取目标、一次认领请求，在调用 Eagle 的 [Item.replaceFile](https://developer.eagle.cool/plugin-api/api/item) 前核对活动库、当前版本、绑定和候选身份。临时 SDK 副本不依赖 CLI 存活。已撤回、已认领或文件年龄已达 30 秒的请求不能启动替换；已经进入 SDK 的调用不能撤销。
- CLI 按同一固定 ID 读回完整索引，只有整文件摘要匹配才认定索引发布成功；继续验证该项涉及的对象。读回等待预算为 30 秒，不向插件传绝对截止时间。未确认时停止本批，不重发。插件未开时，原件可能已导入而索引仍旧；按[对账与续登记](../../../skills/resource-records/references/batch-requests.md#恢复与对账)处理。信箱文件不是日志，不用于恢复。

本机离线测试以真实文件通知连接 Rust 和 Node，用 Eagle 替身检验固定条目替换与读回，不接触真实库：
`cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion`。
