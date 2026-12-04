# Proposal

让操作者为当前 Eagle 库启动原件服务，关窗后继续用 CLI 工作，并从面板查看权限和停止服务。

## Why

旧版插件随窗口关闭而停止，固定默认端口可能与本机服务冲突，深色主题下难以辨读状态。目标 Eagle 构建完成替换后兑现的值也会触发旧版的未知回执，CLI 给出的 HTTP 状态不足以指导处置。

## Outcome

操作者能为目标库维持可撤销的后台会话，并依据 CLI 结果区分替换完成、调用前拒绝和未决写入。

## Scope

### Intended Change

调整 Windows 原件服务的后台会话、端口和面板。CLI 核验监听者后才提交凭据和路径。插件按目标 SDK 的查询与替换契约出具回执，并将处理阶段和诊断交给 CLI。

### Resulting Impacts

交付配套插件与 CLI、随包发布契约、安装升级步骤和仓内验证结果。Eagle 安装、重新加载及真实库试用在结项后由消费项目与用户协作完成。

## Success Criteria

1. 同库关窗后会话持续有效，重开可查看或停止。停止、切库或退出后须手动启动新会话。面板在深浅主题下均可读出库、权限、端口和状态，普通文字对比度至少 4.5:1。
2. 新安装自动选端口，升级沿用旧设置的固定端口。端口冲突时可改用自动。CLI 在同一 TCP 连接验明会话后才发送凭据和路径。
3. CLI 凭单次替换的有效成功回执报告 `published`。写前准备超时的请求停在 SDK 调用前。拒绝与未决结果可据诊断处置，跨库等待区能定位在途替换所属的库和条目。

## Affected Owners

- Windows 插件负责授权与监听、原件访问、SDK 调用、回执和安装说明。[原件服务](../../tools/record-cli/eagle-replace-service/README.md)
- Rust CLI 负责核验回执、记录发布和对账未决候选。[CLI 源码导航](../../tools/record-cli/README.md) · [用户发布契约](../../skills/resource-records/references/eagle-write.md)
