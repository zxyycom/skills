### Case INVESTIGATION-STAGE-DOMAIN-RENAME-001: 领域选择把显式重命名组成删除与新增

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain scope 的身份更正可同时选择旧 ID 与新 ID；旧路径删除、新路径新增按来源位置分别处理，domain 不暂存索引。

Proves:
- 一个真实 domain 批次覆盖新增、移动、删除、交换和旧路径复用；同路径选中旧 ID 与新 ID 时保留新正文，pending 索引和未选正文保持。
