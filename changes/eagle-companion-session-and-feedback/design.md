# Design

由 Eagle 后台单实例持有授权、监听和在途替换，面板随时展示状态，CLI 核验回执后推进发布。

## Context

已核对 Windows Eagle 4.0.0（build 20260401）的宿主脚本。`app/js/plugin/main.js` 将服务模式窗口的关闭动作转为隐藏，`app/js/plugin/index.js` 的插件菜单会重显已有实例。`app/js/plugin/model/item.js` 中，`replaceFile()` 完成复制并等待缩略图刷新，以 `resolve()` 兑现为 `undefined`。

## Goals / Non-Goals

覆盖选择库、授权、关窗、发布、诊断及停止。固定副本的业务模型以现行决策为准。[固定副本决策](../../docs/decisions/261204-eagle-confirm-replacement-by-sdk-completion.md)

## Decisions

### Intended Change

#### 会话和面板

- 用 `serviceMode: true` 和 `multiple: false` 保留单实例。控制器在初始化时清除残留会话并进入停止状态，面板重显时读取当前状态。启动捕获活动库和权限模式，每次启动读写都重新确认。取消、切库或退出即时作废在途授权，会话随停止、切库或退出撤销。
- 先绑定回环地址，再把实际端口交给面板和受保护的会话快照。升级时把旧格式端口解释为固定偏好。即使旧端口被其他服务占用，CLI 也只有在同一 TCP 连接验明监听者持有当前会话密钥后，才发送 Bearer 和路径。
- 根据状态提供设置、启动、取消或停止操作。面板随 Eagle 主题配色，呈现可辨认的焦点、错误和禁用状态。等待区显示在途替换所属的库、条目及已等待时长，切库时仍从在途写记录取库路径。

#### 写入边界和诊断

- 读写共用条目查找。按目标 SDK 的条目形状核对 ID 和删除状态。允许读取零字节原件，替换源必须是经打开句柄验证的非空文件。
- 取得跨会话写占用后，条目查询、源文件验证与可选旧摘要核对共用 6 秒准备预算。进入 SDK 前再次核对预算与会话，迟到的准备结果作废。已进入 SDK 的调用占用写入口直到结束。插件按目标构建的完成语义出具回执，CLI 依据回执区分已发布、调用前拒绝及未决。线协议与对账分别见[插件契约](../../tools/record-cli/eagle-replace-service/README.md#替换post-v1replace)及[发布与恢复](../../skills/resource-records/references/eagle-write.md#显式发布与恢复)。
- 对认证请求提供有界诊断，保留阶段、错误码和经过过滤的错误消息。区别查无条目、原件打开失败以及已进入 SDK 的异常。过滤凭据、设置正文和控制字符。PowerShell 助手以独立错误通道报告原因，标准输出承载设置内容。

### Resulting Impacts

会话证明及回执由配套插件和 CLI 共同消费，须配套升级。插件说明提供已登记目录原位更新及回退步骤，随包契约提供操作和对账规则。仓内验证覆盖传输、SDK 调用边界与面板状态，真实 Eagle 安装、重载和试用在结项后由消费项目与用户补验。

## Risks / Trade-offs

更换 Eagle 构建时，须复核 SDK 的完成和异常语义。会话撤销影响后续授权，已进入 SDK 的调用仍可能改变原件，未知结果按同库同 ID 的独立读取处置。

## Open Questions

无。
