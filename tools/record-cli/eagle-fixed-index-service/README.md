# Eagle 固定索引伴随插件（Windows）

插件为 Resource Records CLI 替换一个已绑定的 Eagle 索引条目。库维护者按[写入指南](../../../skills/resource-records/references/eagle-write.md)配置配套版本、验收和停用；本页说明插件与 CLI 的交接协议。

## 一次替换

1. **CLI 提交**：在同一用户的私有本机信箱准备独占输入目录和完整候选索引，最后原子发布一个 `rr-set-*.request`，指定库、固定条目和新旧摘要。
2. **插件执行**：监听新发布的请求，每个请求最多认领一次。调用 [Item.replaceFile](https://developer.eagle.cool/plugin-api/api/item) 前，检查独立绑定、活动库、当前版本、候选身份及撤回状态。请求文件年龄须小于 30 秒；已进入 SDK 的调用使用插件自己的临时副本。启动时不补跑遗留请求。
3. **CLI 验收**：按同一条目回读完整索引，等待预算为 30 秒。整文件摘要匹配才确认发布，并继续核对涉及的对象。插件面板分别提示单项处理失败或监听停止，不向 CLI 回送结果。未确认时按[恢复与对账](../../../skills/resource-records/references/batch-requests.md#恢复与对账)处理。

## 离线验证

在仓库根运行以下命令。测试使用真实目录通知和 Eagle 替身，不访问真实库。

```sh
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion
```
