### Case RESOURCE-SUCCESSOR-CARD-PREFLIGHT-001: 未证实的卡身份或超限备注不生成可写展示

Tests:
- `test:5c9c8307cad9f7f240b6fcab5be3a1e95fb50ec57a92b9bb71f6614b939864ce`

Tags:
- `resource-records`

Contract:
- 仅身份、标题与受管备注可核实且容量合规的卡，才可进入展示同步。

Proves:
- 分别引入手工标题、删除状态、登记标签缺失、非受管或跨库备注等漂移；预检失败且整卡保持原值，超大正文在容量检查时拒绝。
