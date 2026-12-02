---
title: 将候选脚手架与正文就绪分开判断
id: 261201-separate-candidate-scaffold-and-body-readiness
status: active
alignment: aligned
createdAt: 2026-12-01T15:22:41Z
purpose: 让决策候选先稳定创建并继续编辑
background: 候选创建与正文完成和语义审核是独立阶段
decision: 分别报告结构与正文就绪，不覆盖创建并如实报告失败
tags:
  - decision-records
  - validation-boundaries
relations:
  - type: 修订
    target: separate-candidate-scaffold-from-body-readiness
    summary: 保留就绪边界并更新写入和预演方式
---

## 目的

决策候选先获得稳定、可查询的身份，再完成正文与审核，正式索引和图只承接已建立记录。

## 背景

创建时可先明确 metadata 和预期前序，但正文和语义审核可能晚于创建。结构合法不等于已审核；独占创建可防覆盖，但写入失败仍可能留下部分文件。

## 决策

- 采用: candidate 可以是身份、frontmatter、关系语法和固定章节形状合法的 scaffold；分别报告 scaffoldValid 和 bodyReady，不以结构就绪替代语义审核。
- new action 以显式 metadata 独占创建、不覆盖已有目标；正文未完成或 alignment 未预演不撤销创建。初始化失败可留下部分文件，按已知和未知写入结果检查现场，不视为零写入。
- 只有 body-ready candidate 才能由 publish 或 evolve 建立，建立前仍需语义审核和授权。候选不因 scaffold 存在进入正式索引或关系图。
- batch 对单个 publish 或 evolve action 的预演复用准备逻辑，零写入且不保存凭据；执行重新读取并验证当前输入及来源。
