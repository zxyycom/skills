---
title: 以共同动作维护记录候选生命周期
id: 261201-unify-record-candidate-lifecycle-through-actions
status: active
alignment: aligned
createdAt: 2026-12-01T15:22:41Z
purpose: 两域用共同动作表达候选创建审核建立和删除
background: 结构化写入和统一查询取代旧命令形态但生命周期门禁仍需共同表达
decision: 两域以结构化动作和统一查询承接候选生命周期及领域确认
tags:
  - common-denominator-design
  - decision-records
  - naming
  - project-tooling
  - record-lifecycle
relations:
  - type: 修订
    target: 260922-unify-record-candidate-lifecycle-actions
    summary: 更新输入入口并保留候选生命周期边界
---

## 目的

两个领域从候选创建到正式建立和删除使用共同动作词汇、预演语义和结果层次；首次建立与历史记录重新启用分为明确状态转移。

## 背景

原决策统一候选动作并区分首次建立与重新启用。结构化写入和统一 show 取代旧子命令与确认选项的输入形态，不改变领域审核及历史门禁。

## 决策

- 采用: 两域以 new、publish 和 discard action 表达不存在、候选、正式记录及删除；候选列表和详情由 show 的 candidate 模式读取。publish 可用短命令或 batch action，两种入口都支持预演；正式执行重新读取。
- Decision publish 只建立显式候选并要求 alignment，按候选关系归档活动前序；reactivate 只执行 archived 到 active，复合演进由 evolve 承担。
- discard 按稳定 ID 选择候选或正式记录；进入 HEAD 的目标须显式确认 delete_recorded，调查自有资源删除另须确认 delete_owned_resources，并保留共享引用门禁。被取代入口不保留兼容别名。
- 结构、正文、领域条件、语义审核与授权分别判断；领域门禁失败和参数形态错误分别报告。完整关系 ID 可指向尚未建立的目标，name 按可用身份唯一解析。
- 候选详情只准备所选候选与必要依赖；列表对单份非法内容可 warning 并跳过，显式目标、安全或可见身份冲突仍失败。合法发布索引提供正式身份与位置。仅在索引确实缺失时，按领域确认是否为首次候选集合：Decision 安全读取所需 header；Investigation 只枚举目录成员确认是否已有正式来源。已有正式来源而缺索引，或索引损坏时，先显式恢复。创建成功与 readiness 分开，publish 承担最终闭合。
