# Proposal

精简决策与调查报告的业务 CLI：用 `show` 查阅记录，用 YAML 表达写入，给审核后常用的简单动作保留短命令。

## Why

创建一条决策需要标题和三项摘要；维护多条关系需要把来源、目标和摘要配对。把字段写在对应对象下，比在命令行中靠顺序分组容易核对。反过来，审核完一条记录，只想发布、标记对齐或归档时，先建请求文件反而多一步。

## Outcome

读者从同一入口浏览、搜索和查看记录；作者能用一份请求表达单项或有序的多项写入，也能直接执行保留的短命令。正文、审核与领域事务仍由各自的记录流程负责。

## Scope

### Intended Change

调整两域原生 CLI 的查阅模式、写入入口、命令帮助和批次返回。命令取舍见[接口设计](design.md)，输入字段见[YAML 请求](yaml-requests.md)。资源 CLI 只提供调用形式的参考；本 Change 不改其业务接口，也不改记录、索引格式或仓库短命令。

### Resulting Impacts

被取代的业务子命令直接退出；承接现行决策中的入口约定，同步两域的使用说明、调用点、测试证据和同版原生分发输入。保留各领域的查询来源、审核条件、关系闭合和失败恢复边界。

## Success Criteria

1. `show` 的五种模式各自返回正确来源和结果；无效组合报错，调查多源查询保留每个来源的成败。
2. 两域支持的每个业务写入都能用 YAML 表达；单项、多项及同一动作的多个目标可区分。保留的短命令与对应 YAML 动作产生等价的领域结果。
3. 静态校验和预演零业务写入；任何一项的语法或字段不合法，整份请求在写入前拒绝。领域前提按执行时的状态逐项检查；出错后能区分已完成、失败或未知、未执行。专用确认只对相应操作生效。
4. 同版帮助、skill 示例与仓库调用者只使用有效入口；隔离集合中的原生测试和交付检查能复现上述结果。

## Affected Owners

- 参数、分派、序列化和原生测试：[Record CLI](../../tools/record-cli/README.md)、[机器协议](../../tools/record-cli/protocol.md)；事务责任见[共同记录操作模型](../../tools/record-operations/model.md)。
- 领域契约与随包说明：[决策](../../skills/decision-records/SKILL.md)、[调查](../../skills/investigation-report/SKILL.md)；仓内工作流见[记录维护入口](../../docs/record-maintenance-workflow.md)。
- 原生与 skill 版本绑定：[源码与分发](../../docs/tooling-distribution.md)；受影响测试节点的 Case 与快照：[测试证据维护](../../docs/test-maintenance.md)。
