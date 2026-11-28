### Case RESOURCE-BATCH-RECONCILIATION-001: 日志决定不确定结果与对账边界

Tests:
- `test:4bcaa22beabf97e86fe7e225b3f8e61729f0fcadfba2952294a12183a0c93547`
- `test:5c39d6d8fbbfbe4a745395ffe4096dee2659646dab133219dfdc5ea176a331a5`
- `test:61bbc988ab735c6d6c92b900677db317d8d9106d89357a2aaa202418f82337fc`
- `test:bba4c66dfe56e8236ed380b798657908b6e909b78041c5b84452d5d7b4cbb883`

Tags:
- `resource-records`

Contract:
- 缺回执、已有持久回执但读回失败、日志损坏都不可重放或续跑；已知证据与不足证据分开报告。

Proves:
- 真实私有日志分别验证缺回执、已有持久回执、日志损坏与离线重启；区分既有证据和当前回读失败，确认重启不提交或重读已移走的登记源。
