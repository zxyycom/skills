### Case INVESTIGATION-STAGE-UNRELATED-RESOURCE-SYMLINK-001: 未选 owner 符号链接不阻断 domain 暂存

Tests:
- `test:b9605ff83fe01601a7ffb5d335cd625f39180068ccf0af60b2a0db8d58cdada1`

Tags:
- `investigation-report`

Contract:
- 局部 domain 不把未选 owner 的符号链接作为所选记录的门禁或暂存对象。

Proves:
- Unix 真实 Git 中，未选 owner 指向外部目录时，所选报告仍成功暂存；未选链接未暂存，链接与外部哨兵内容保持。
