---
title: 按后继独立声明完整关系
id: 261201-maintain-per-successor-complete-relations
status: active
alignment: aligned
createdAt: 2026-12-01T15:24:00Z
purpose: 在闭合多后继事务中为每个成员表达完整最终关系
background: 统一覆盖难以表达不同后继的关系和摘要，结构化输入允许逐项核对
decision: 各后继分别保留原关系或提供完整替换，事务统一验证闭合
tags:
  - decision-records
  - record-relations
relations:
  - type: 修订
    target: 260912-support-per-successor-complete-relation-replacements
    summary: 用逐后继结构化输入替代旧统一覆盖
---

## 目的

让一次闭合的多后继事务能为各成员表达和审核不同的完整最终关系，保留事件闭合和记录字段保护。

## 背景

多个后继可能指向不同前序，或对同一前序有不同摘要。统一覆盖不能表达这些有效事件；逐边追加或手工修改又破坏完整替换和事务边界。

## 决策

- 采用: evolve action 显式选择闭合事件的完整 successor 集合，包括关系不变的成员；成员集合不要求所有人的关系相同。
- 每个 successor 省略 relations 时保留其完整原值；显式列表是完整 replacement，空列表清空。逐项结构化输入取代旧的无分组统一覆盖。
- replacement 不与旧关系合并，summary 属于对应关系；未提供的旧摘要随完整替换移除。已建立 successor 的正文、status、alignment 和 createdAt 不因关系维护隐式改变。
- 事务先汇集最终集合，核对历史、拓扑闭合和完整 before/after。复合事务及失败边界由[闭合生命周期事务](261201-evolve-decision-lifecycle-with-structured-actions.md)承接；拆分和重划策略由其领域规则与相应决策承接。语义闭合由 agent 独立审核。
