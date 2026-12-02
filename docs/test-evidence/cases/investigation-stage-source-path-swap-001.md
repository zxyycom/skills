### Case INVESTIGATION-STAGE-SOURCE-PATH-SWAP-001: 同选报告交换位置时保留两个当前版本

Tests:
- `test:8f714efc28aa85a3823ec87e631ca4ebe96a79756196c2e0581f6098a1f7fb44`

Tags:
- `investigation-report`

Contract:
- 同选报告交换 sourcePath 时，domain scope 保留两份当前报告而不误删除路径。

Proves:
- 真实 Git 中两个路径的 pending 内容分别为交换后的两个 ID 正文；HEAD、pending 索引和工作区索引各保持既有内容。
