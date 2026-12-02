# 固定索引隔离试验

此目录是独立的试验窗口，不是日用固定索引服务插件。日用构建不启用试验传输，也不通过初始化检查读取历史指针；配置试验环境变量会明确报错。

仅为离线测试或已明确授权的隔离试验构建 `record-cli` 时，可显式启用非生产 feature `eagle-maintenance-trial`。该 feature 同时开放历史索引只读诊断与试验传输，不改变旧指针禁止发布的规则。试验传输仍须在 Windows 上显式绑定 `test.library` 和库 ID `fixed-index-trial`，不得用于真实库。正式固定索引服务不需要此 feature。

定向测试可在仓库根目录运行：

```sh
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --features eagle-maintenance-trial resource_records::eagle::tests::current
```

测试使用 fixture，不代表真实 Eagle 客户端、插件安装或发行版验收。
