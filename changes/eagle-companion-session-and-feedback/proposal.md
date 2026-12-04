# Proposal

让操作者为当前 Eagle 库启动一次原件服务，关窗后继续用 CLI 工作，再从同一面板查看权限和停止服务。

## Why

当前插件随窗口关闭而停止，默认端口可能已被其他插件占用，运行状态在深色主题下难以辨读。Eagle 完成替换后还可能被插件误报为失败，CLI 只显示 HTTP 状态码，操作者难以判断能否再试。

## Outcome

用户能在 CLI 看到已确认的发布结果，或看到失败发生在哪一步、底层原因及下一步操作。读写权限始终绑定到用户启动服务时选择的库。

## Scope

### Intended Change

调整 Windows 原件服务的后台会话、端口和面板，按目标 Eagle SDK 的查询与替换契约出具回执，打通插件到 CLI 的错误信息。

### Resulting Impacts

插件和 CLI 配套交付，更新固定副本发布契约及消费项目的安装说明。资源命名、逻辑 ID 和业务索引内容由资源整理任务负责。

## Success Criteria

1. 控制面板关闭后，同库授权持续有效。重开可查看并停止原会话。停止、切库或退出后，再次读写需要重新授权。
2. 自动端口可与其他本机服务共存。已保存的固定端口可用，发生占用时能在面板改用自动。深浅主题下均可读出库、权限、端口和状态，普通文字对比度至少 4.5:1。
3. CLI 凭单次替换的成功回执报告 `published`。拒绝、仍在执行和结果未决各有对应反馈，操作者能判断原件是否可能已写入。

## Affected Owners

- Windows 插件负责授权与监听、原件访问、SDK 调用和回执。[原件服务](../../tools/record-cli/eagle-replace-service/README.md)
- Rust CLI 负责核验回执、记录发布和对账未决候选。[CLI 源码导航](../../tools/record-cli/README.md) · [用户发布契约](../../skills/resource-records/references/eagle-write.md)
- 消费项目负责固定目录的安装与 Eagle 实际加载。交接物为配套版本、安装步骤和验收结果。
