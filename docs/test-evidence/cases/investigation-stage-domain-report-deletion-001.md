### Case INVESTIGATION-STAGE-DOMAIN-REPORT-DELETION-001: stage --scope domain stages report deletion with the owner tree for a baseline-only ID

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- baseline-only 报告 ID 在 domain scope 暂存报告与 owner 资源删除。

Proves:
- 真实 Git 中 HEAD 报告和 owner 资源均从 pending 删除，未选报告 pending 保持。
