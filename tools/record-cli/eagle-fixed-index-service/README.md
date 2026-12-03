# Eagle 固定索引伴随插件（Windows）

本目录保存**旧信箱制品**的插件与交接协议。配置和停用以该制品随包的 `references/eagle-write.md` 为准。使用 `--index-path` 的程序配套的是[本机原件服务](../eagle-replace-service/README.md)，不消费本页信箱。

## 一次替换

1. **CLI 提交**：在同一用户的私有本机信箱准备独占输入目录和完整候选索引，最后原子发布一个 `rr-set-*.request`，指定库、固定条目和新旧摘要。
2. **插件执行**：监听新发布的请求，每个请求最多认领一次。调用 [Item.replaceFile](https://developer.eagle.cool/plugin-api/api/item) 前，检查独立绑定、活动库、当前版本、候选身份及撤回状态。请求文件年龄须小于 30 秒；已进入 SDK 的调用使用插件自己的临时副本。启动时不补跑遗留请求。
3. **旧 CLI 验收**：按同一条目回读完整索引，等待预算为 30 秒。整文件摘要匹配才确认发布，并继续核对涉及的对象。插件面板分别提示单项处理失败或监听停止，不向 CLI 回送结果。未确认时保留请求、候选与原件，按旧制品随包的 `references/batch-requests.md` 对账。

## 离线验证

复核旧信箱行为时，在配套历史源码的仓库根运行以下命令（如 `57ea0525`）。该版本的测试使用真实目录通知和 Eagle 替身；当前工作树的同名测试集合不能代签旧制品。

```sh
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records::eagle::tests::companion
```
