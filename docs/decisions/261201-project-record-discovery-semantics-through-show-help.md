---
title: 将记录发现语义投影到 show 帮助
id: 261201-project-record-discovery-semantics-through-show-help
status: active
alignment: aligned
createdAt: 2026-12-01T14:51:37Z
purpose: 让统一查询入口帮助解释来源、覆盖与后续读取
background: 查询模式统一后，调用者仍须区分结果来源和候选边界
decision: 两域 help show 投影查询模式及示例，完整契约仍由领域拥有
tags:
  - cli-help
  - decision-records
  - investigation-report
  - responsibility-boundaries
relations:
  - type: 修订
    target: 261004-project-record-discovery-semantics-into-cli-help
    summary: 统一入口保留发现语义投影
---

## 目的

让两域统一查询入口的帮助足以选择发现模式、解释结果边界并继续读取，同时保持帮助与领域契约的单向投影。

## 背景

原判断由 list 和 search 命令帮助承载发现语义。统一 show 后，正式列表、搜索、正文及候选列表和详情共享入口；来源、筛选、覆盖与候选边界仍须明确。

## 决策

- 采用: 两域 `help show` 用紧凑语义和示例解释各查询模式、来源、筛选与关系参数依赖、结果上限和 warning，区分候选与正式记录。
- 命中身份后通过 `show <selector>` 读取完整正文和直接关系；截断或未核对当前性限制结论。
- 精确查询、降级和机器结构由领域契约、Schema 与实现承接；帮助投影须核对一致性。恢复、复用、复查及授权政策仍由行为入口拥有。
