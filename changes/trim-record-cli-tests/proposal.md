# Proposal

本计划承接三个记录 CLI 的存量 Cargo 测试取舍与验收。

## Why

Windows 基线的完整串行测试约需 248.3 秒；重复预期、多进程夹具与失效诊断也增加了长期维护成本。

## Outcome

逐项重新举证，保留能独立发现值得长期拦截的错误、且形态与总成本合理的测试。完整 Cargo 仍走原入口；插件用例可独立执行，并由相关变更及完整门禁运行。

## Scope

### Intended Change

审查 Windows 基线的 661 个 Cargo 节点及嵌套场景，按具体风险保留、收窄、按变更审阅或退出。生产行为不变；插件测试去掉 Cargo 包装后，服务和 Windows 设置权限分别订阅实际输入。

### Resulting Impacts

同步运行入口、触发和维护说明，更新受影响的 Case、派生索引与平台声明。历史报告保留形成时证据；存续 Case 只登记当前节点直接支持的观察。

## Success Criteria

- 逐名对照原清单、裁决和最终枚举；完整执行保留节点，既有平台限制如实报告，不用筛选、忽略或并发变化缩短验收。
- Windows 同口径串行验收分别报告完整 Cargo 和插件墙钟及合计，合计不超过 60 秒。上限只验收最终集合，不参与单项裁决。
- 证据引用、输入触发和相关 Gate 通过；区分本次 Windows 隔离验证与 Unix、真实 Eagle 及完整 CI 的未验证范围。

## Affected Owners

[测试维护](../../docs/test-maintenance.md)、[Test Design](../../skills/test-design/SKILL.md)、[证据账本](../../skills/test-evidence-review/SKILL.md)、[Gate 执行](../../docs/gate-execution.md)、[插件隔离验证](../../tools/record-cli/eagle-replace-service/README.md#隔离验证)。
