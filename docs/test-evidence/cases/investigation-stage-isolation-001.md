### Case INVESTIGATION-STAGE-ISOLATION-001: index scope 仅写所选报告的索引投影

Tests:
- `test:377f869a34af709f3f1366295acf1d3e0190cb773fe725973ce69f242045e849`

Tags:
- `investigation-report`

Contract:
- index scope 的暂存更新只包含派生索引，不将报告正文纳入写集。

Proves:
- 真实 Git 的调查索引入口只更新 investigation-index.json；所选记录的工作区正文不可发布，仍能完成索引暂存，正文不进入 pending。
