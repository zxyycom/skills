# Tasks

先完成插件与 CLI 的配套改动，再用轻量夹具核对失败边界，最后在 Eagle 验收一次完整发布。

## Readiness

- [x] 0.1 已按目标 Eagle 构建核实单实例服务的创建、隐藏、菜单重开、切库通知及宿主销毁路径。已对照插件设置读写与 CLI 快照读取入口，确定固定端口兼容、回执归属和验收范围。[设计依据与职责](design.md)

## Implementation

- [ ] 1.1 在 manifest、面板入口和控制器接入后台单实例，实现授权、待授权取消、切库与停止。由控制器维护跨会话写占用及在途状态。[插件入口](../../tools/record-cli/eagle-replace-service/main.cjs)
- [ ] 1.2 调整插件设置和 CLI 快照读取，实现固定偏好兼容、自动绑定、实际端口发现及冲突处置。[插件设置](../../tools/record-cli/eagle-replace-service/settings.cjs) · [CLI 会话发现](../../tools/record-cli/src/resource_records/eagle/http/settings.rs)
- [ ] 1.3 修正 SDK 条目查询、空替换源守卫和单次替换回执。贯通原件服务、设置助手及 CLI 读写入口的错误码与具体原因。[原件服务](../../tools/record-cli/eagle-replace-service/service.cjs) · [CLI 传输](../../tools/record-cli/src/resource_records/eagle/http.rs)
- [ ] 1.4 完成面板的运行与停止布局、深浅配色、键盘操作、等待和恢复提示。[面板](../../tools/record-cli/eagle-replace-service/index.html)
- [ ] 1.5 同步固定副本决策、插件说明、随包发布契约及受影响的既有用例。向消费项目交付配套版本与固定安装目录更新步骤。

## Verification

- [ ] 2.1 审阅 SDK 的查询、零字节读写和兑现分支。用已有轻量夹具各观察一次原件打开失败、替换调用前故障、调用后异常，核对 CLI 原因、调用次数及候选去留。用受控 Promise 观察迟到授权和延迟完成时的状态与写占用。
- [ ] 2.2 核对 Eagle 已加载的插件和 CLI 版本。在获准的验证条目上，保持 AI 模型套件运行，自动选端口启动读写、关窗、执行一次 `sync`。确认单次替换直接得到 `published`，无需写后回读。重开显示同一会话且可停止。另核对切库和退出后需重新授权。
- [ ] 2.3 在 Eagle 深浅主题复看运行和停止两态，取色核对普通文字对比度至少 4.5:1，检查长库路径、端口、权限、主要操作和冲突提示。
