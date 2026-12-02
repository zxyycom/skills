---
title: 以结构化动作维护正式记录关系
id: 261201-maintain-formal-relations-with-structured-actions
status: active
alignment: aligned
createdAt: 2026-12-01T14:51:38Z
purpose: 让两域正式关系修正保留完整替换和共同事务
background: 来源及关系用结构化字段对应，避免命令行分组歧义
decision: set-relations action 按来源完整替换并核对 before 与 after，各域保持图与生命周期约束
tags:
  - common-denominator-design
  - decision-records
  - investigation-report
  - record-relations
  - shared-protocols
relations:
  - type: 修订
    target: 261004-maintain-formal-record-relations-with-shared-input-contract
    summary: 结构化 action 承接完整替换及事务
---

## 目的

两域正式关系修正使用共同的完整替换和审核协议，并与复合生命周期演进按实际写入范围分工。

## 背景

两域均需为每个来源提供完整关系、绑定边摘要并核对 before/after。原命令行分组依赖参数顺序；结构化 action 能将来源和关系放在一起核对，而不改变领域事务。

## 决策

- 采用: 两域 `set-relations` action 原地替换已建立正式记录的关系及派生索引，保留其他 metadata 与正文（如 Decision 的状态、alignment 和 createdAt，或 Investigation 的 formedAt），不建立候选或归档前序；最终图须满足领域约束。生命周期变化使用对应领域事务。
- 请求中的每个 source 唯一，并显式提供完整 relations 列表；空列表清空。target 在来源内唯一，摘要属于对应边。替换不合并旧关系，未提供摘要的边移除旧摘要。多个来源在同一个 action 中作为单一事务验证和写入。
- 预演和正式成功均提供完整 `relationReview` 的 phase、action 及 before/after；预演零写入且不是执行凭据，正式执行重新读取验证。失败不伪造成功 review。
- 候选初始关系在来源维护并于 publish 审核。Decision 的 evolve 支持每个后继保留原关系或提供完整 replacement；复合生命周期与拓扑闭合仍由领域负责。
- 共同操作负责顺序、阶段证明和失败边界；relation type、图闭合、生命周期、资源归属及结果映射归各域。两个 skill、CLI、公开程序化边界和持久格式保持独立，不建立通用记录平台或跨调用缓存。
