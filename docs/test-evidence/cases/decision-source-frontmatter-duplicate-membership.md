### Case DECISION-SOURCE-DUPLICATE-MEMBERSHIP-001: 检查将无效候选纳入身份重复检测

Tests:
- `test:2e9db4e3324097faff1e6a2d5a58daa56abdb725f47ba8ddeebcd0f539e2819a`

Tags:
- `decision-records`

Contract:
- 可提取声明 ID 的无效候选仍参与 check 的身份重复检测。

Proves:
- 真实 CLI check 对正文无效但与正式来源同 ID 的候选报 `duplicate-id`，不会改写候选、正式来源或索引。
