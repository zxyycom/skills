### Case RESOURCE-SUCCESSOR-PARENT-CONSISTENCY-001: 显式历史前序保持一致且不可改写

Tests:
- `test:1dcc4ac1780c9f4db57e4906100e6ba3d0c71e6af7615e404cbe33250d528fe8`
- `test:6e0d56d9309bcaa426c0dd0c477ed9dd91297106e19f58f79618f134a809ac78`

Tags:
- `resource-records`

Contract:
- 显式 version-parent 与版本内前序相符时只投影一条边，不符时拒绝整个矛盾投影。
- 普通关系编辑不可删除或改写已登记的整版前序，即使历史快照没有另行声明父版。

Proves:
- 一致时检查单边及原关系 ID；再添加指向另一前序的边，投影失败并标明冲突类型与后继端点。明确标为迁移旧记录且未声明直接前序时，两条既存历史边保留。
- 对只有显式前序边的历史版本，现行本地批次分别尝试删边和改指另一确切版本，均报告未应用及前序不可改写，库外主 JSON 原字节不变，不触及媒体。
