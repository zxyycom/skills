---
title: 以结构化动作执行闭合决策演进
id: 261201-evolve-decision-lifecycle-with-structured-actions
status: active
alignment: aligned
createdAt: 2026-12-01T15:22:41Z
purpose: 以完整后继集合共同维护决策关系生命周期与索引
background: 结构化后继替代命令行分组，多文件顺序写入须如实报告恢复边界
decision: evolve action 负责复合生命周期事务并验证最终关系闭合
tags:
  - decision-records
  - record-relations
  - responsibility-boundaries
relations:
  - type: 修订
    target: 261004-evolve-decision-lifecycle-through-closed-strategies
    summary: 保留闭合责任并更新结构化输入和失败边界
---

## 目的

为决策复合生命周期演进提供统一事务 owner，完整验证后继集合及最终关系，并与正式关系原地修正分工。

## 背景

单后继、拆分和重划的拓扑不同，但都需验证完整成员和最终图。结构化后继列表替代命令行分组；多文件顺序写入不能承诺自动回滚或跨文件原子性。

## 决策

- 采用: evolve action 统一承接决策复合生命周期事务；只修正式关系而不改变生命周期时使用 set-relations action。选择完整后继集合，验证最终关系、直接前序及受影响对象，再维护生命周期、后继和索引。
- 关系策略只提供形状与闭合不变量，写入和索引由事务负责。单前序拆分须完整自包含后继；多前序多后继重划须形成连通闭合的稀疏二部图。精确形状归领域规则，语义承接由 agent 独立审核。
- 每个 successor 显式声明身份和 alignment；省略 relations 保留原值，列表完整替换，空列表清空。摘要属于对应关系；relationReview 提供完整 before/after。单候选可由 publish 建立，多成员或组合生命周期由 evolve 处理。
- evolve 可在明确选择与删除授权覆盖范围内组合 discard；不自动继承关系，不因重划扩大删除范围。
- 预演不写入、不保存执行凭据；执行重新读取和验证。多文件可能部分写入或结果未知，按实际结果与诊断检查现场，不假定自动回滚或严格原子性。
