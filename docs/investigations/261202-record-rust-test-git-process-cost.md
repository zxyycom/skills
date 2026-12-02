---
title: "Record Rust 测试套件的 Git 进程开销"
id: "261202-record-rust-test-git-process-cost"
formedAt: "2026-12-02T04:01:03Z"
question: "决策和调查报告底座测试的耗时集中在哪里，哪些 Git 开销可以在保持真实暂存证据的前提下降低？"
tags:
  - "decision-records"
  - "investigation-report"
  - "performance"
  - "record-cli"
  - "regression-testing"
relations: []
---

## 形成时背景

决策与调查共用 [Record CLI](../../tools/record-cli/README.md) 原生套件。用户报告 Windows 的 `git_stage` 单跑耗时 154.42 秒；[较早的 Windows 门禁排查](261130-windows-selected-gate-fixtures.md)只测到原生套件整体耗时，未按目标归因。

## 调查目的

定位原生测试的 Git 开销，区分测试夹具和被测暂存流程可省的操作，并保留真实 Git 才能证明的行为。以完整目标的 Git 启动次数比较工作量，以各平台独立测得的用时评估提速。

## 调查范围与依据

- **Linux 基线**：`867859b371d806af4eab55d3a91306686741d569`，Record CLI 0.2.22、Git 2.53.0、Rust 1.98.1、Bun 1.4.4；Linux x86_64，cgroup CPU 配额约 4 核，宿主非独占。用现有产物和默认测试线程，`bun run test:record-rust` 的三次无跟踪样本均为 574 项通过。
- **进程计数**：另跑相同入口，令 `GIT_TRACE2_EVENT` 指向私有临时文件，按唯一会话的 `start` 计数，以 `cmd_name` 分类。计数含夹具、被测实现、断言和 Git 子进程；不使用可能重复的 `exit`。基线的整组计数与逐项 `--exact` 计数相同。
- **Windows 对照**：用户提供单次分阶段耗时；源码 revision、命令、工具链及 Trace2 未核实。Windows 和 Linux 的测试节点数不同。

## 调查结果与边界

**Linux 上完整 `git_stage` 的 Git 启动由 2,550 次降到 406 次（约 84%），优化后 23 项全部通过。** Windows 用户样本足以定位热点，但未复测同一版本的提速幅度。

### 基线：负载集中在哪里

| 目标 | Linux 无跟踪墙钟（三次） | Windows 用户样本 |
| --- | --- | --- |
| 原生套件 | 9.28 / 8.31 / 24.85 秒 | — |
| `git_stage` | 2.88 / 2.31 / 7.30 秒（62 项） | 154.42 秒（58 项） |
| `resource_records` | 2.83 / 2.31 / 5.48 秒（48 项） | 6.19 秒（50 项） |
| `resource_successor_cli` | — | 0.13 秒（1 项） |
| 编译 | — | 25.58 秒 |

Linux 基线全套 3,615 次 Git 启动，`git_stage` 占 2,550 次；`resource_records` 单独跟踪为零。`git_stage` 启动最多的四项合计 593 次：调查附件 scope 189 次、决策正文 scope 158 次、历史索引缺失 125 次、调查附件根缺失 121 次。热点包含重复完整暂存、仓库查询和夹具准备。

仅给测试进程及后代设置 `maintenance.auto=false` 的对照去掉 120 次维护进程，其他 Git 子命令计数不变；默认与关闭维护的无跟踪中位数是 3.86 / 2.70 秒（各三次）。宿主非独占，保留进程差值作为因果证据，墙钟差值只描述该样本。

### 已实施：减少哪些开销，保留哪些证据

| Linux `git_stage` 检查点 | 通过节点 | Git 启动 |
| --- | ---: | ---: |
| 基线 | 62 | 2,550 |
| 清理早期重复读取及夹具 | 62 | 2,442 |
| 下沉规则矩阵、合并部分真实 Git 流程 | 40 | 974 |
| 合并真实读写边界及简化提交夹具 | 23 | 493 |
| 复用已验证索引、批量断言并省去无关提交 | 23 | 439 |
| 合并仓库身份查询、在进程内验 Git blob、复用定位正文 | 23 | 407 |
| 审查后补强真实索引删除证据并合并 blob 断言 | 23 | 406 |

- **测试形态**：选择器、索引投影及诊断在所属逻辑层验证；HEAD、对象缺失、Git 索引锁、实际暂存字节与 CLI 接线由对应真实入口检查。具体断言由[测试证据账本](../test-evidence/test-evidence-index.json)承接；同用例复用历史，跨用例保持各自可变仓库隔离。
- **暂存实现**：同一次准备复用已验证的索引、成员和选中的内容；保留 Git 对象写入、发布前仓库检查、索引更新和写后读取。最新一轮 `rev-parse --show-toplevel` 55 → 41，`--show-prefix` 6 → 0，`hash-object` 40 → 29。复用已读正文可减少批次中的对象读取；批次仍要读取其他对象时，进程数不变。

### 复跑口径

```bash
bun run test:record-rust
cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --test git_stage -- --include-ignored
```

先用已构建产物测墙钟，再用完整原生目标统计进程，分别记录 revision、工具链和通过节点数。Windows 复测应固定基线与实施后各自的 revision 和工具链；跨平台对照再对齐 revision 和执行入口。406 次只代表 Linux 的这次完整 `git_stage`，不是原生套件总数、Windows 耗时或发布实机证据。
