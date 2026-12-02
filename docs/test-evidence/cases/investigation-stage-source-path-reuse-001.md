### Case INVESTIGATION-STAGE-SOURCE-PATH-REUSE-001: 身份更正共用文件位置时保留所选新报告

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- domain 同选新旧 ID 且共用路径时，工作区新 ID 当前路径不得被旧 ID 删除。

Proves:
- 同一真实 domain 批次同时选择旧 golf 和新 hotel，复用同一 reused.md 路径并暂存新身份的完整字节，pending 索引及未选内容保持。
