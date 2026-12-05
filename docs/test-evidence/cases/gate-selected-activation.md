### Case GATE-SELECTED-ACTIVATION-001: 原生调度只执行必要集及所选能力依赖闭包

Tests:
- `test:6c0a0d661d04681a410d5e4e4b1eddeecb63a6e0dd743e5d2e18357e1f5d0351`

Tags:
- `repository-tooling`

Contract:
- selected 保留完整 catalog，只运行 quick 必要集、显式所选能力的检查及其成功前置。
- 必要集不因能力 flag 未选而关闭；含维护代码的领域追加 file/function metrics 及 typecheck、lint、format:check，duplicate-detection 仍只订阅 repository-code；validate 只由 repository-validation 或 skill-validator 选中。

Proves:
- 真实 Vibe 调度在替换执行器的 catalog 上逐项核对结果。`gate-tests` 选择 Gate 自测，`record-rust` 选择 Rust 和决策、调查集合检查，`mcpshell` 选择三个检查及生成前置。代码领域均带入代码质量五项，重复和联合选组只执行一次。
- 单选 `repository-material` 时，调度器在六项必要检查之外只运行全库测试证据目录检查。单选 `record-rust` 时该项保持未选中。
- 六项必要 Check 始终执行；无代码的 decision-collection 只追加决策集合检查、不激活代码检查；repository-code 另加 duplicate-detection；repository-validation 和 skill-validator 均追加 validate，后者的生成检查保持前置。
- selected Definition 中 typecheck、lint 与 format:check 继续使用不带路径裁剪的原 package script argv；选组只影响三项命令的激活，不冒称它们的全仓输入已裁剪。
- CLI 不调用全工作区准备或 receipt 发布，controls 只携带去重所选 flags；性能摘要基于原生终态如实给出请求组、适用与执行 ID、计数及真实生成前置，不把直接选中的代码质量项误列依赖，无 gate-incremental.json。
