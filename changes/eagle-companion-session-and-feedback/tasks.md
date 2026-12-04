# Tasks

完成插件与 CLI 的配套改动，用仓内隔离运行和面板预览验收，向消费项目交付实机试用步骤。

## Readiness

- [x] 0.1 已按目标 Eagle 构建核实单实例服务的创建、隐藏、菜单重开、切库通知及宿主销毁路径。已对照插件设置读写与 CLI 快照读取入口，确定固定端口兼容、回执归属和验收范围。[设计依据与职责](design.md)

## Implementation

- [x] 1.1 后台单实例负责授权、取消、切库和停止。控制器在会话之间保留已进入 SDK 的写占用及所属库。[插件入口](../../tools/record-cli/eagle-replace-service/main.cjs)
- [x] 1.2 兼容已保存的固定端口，支持自动监听和冲突处置。CLI 从受保护快捷取得实际端口，在同一连接验证服务身份后发送凭据及路径。[插件设置](../../tools/record-cli/eagle-replace-service/settings.cjs) · [CLI 会话验证](../../tools/record-cli/src/resource_records/eagle/http/companion.rs)
- [x] 1.3 修正条目查询、空替换源守卫和 SDK 单次完成回执。写入前准备有统一期限，读写入口及设置助手报告阶段和具体原因。[原件服务](../../tools/record-cli/eagle-replace-service/service.cjs) · [CLI 传输](../../tools/record-cli/src/resource_records/eagle/http.rs)
- [x] 1.4 面板显示运行、停止、端口冲突及 SDK 等待状态，支持深浅主题及键盘操作。[面板](../../tools/record-cli/eagle-replace-service/index.html)
- [x] 1.5 已同步固定副本决策、插件说明、随包发布契约和测试证据目录。插件 `0.3.0` 配套 CLI `0.2.28`，固定目录的更新和重载步骤见[插件说明](../../tools/record-cli/eagle-replace-service/README.md)。

## Verification

- [x] 2.1 隔离回环观察到原件打开失败、零字节原件可读、空替换源调用前拒绝、SDK 抛错未决及正常兑现成功。受控 Promise 验证了迟到授权作废，以及 SDK 调用跨会话仍占用写入口。Rust 发布用例与回执核对覆盖候选去留和失败阶段。
- [x] 2.2 隔离宿主隐藏／重显只刷新原控制器。固定端口冲突后可改用自动，停止与切库撤权。配套 release CLI 报告 `0.2.28`，三个原生描述符校验通过。AI-ready 文档、编码规范、Test Design 审核均完成。五个相关 Gate 范围 28/28 通过，含 Rust、插件、ACL、决策与证据目录。
- [x] 2.3 用 Chrome 在 520 × 540 像素复看深浅主题的运行、停止及端口冲突六种组合。可见文字最低对比度 5.75∶1，长路径换行，无横向溢出，主操作具有可见键盘焦点。
