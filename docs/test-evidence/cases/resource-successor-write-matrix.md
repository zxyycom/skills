### Case RESOURCE-SUCCESSOR-WRITE-MATRIX-001: 同号换号与部分换件保持原端点

Tests:
- `test:03cdb9b02c72f4beba875c131fbc24be7a347597fd9b85c239aa2d1b8a1a3d30`

Tags:
- `resource-records`

Contract:
- 后继切换当前版而不改前序的快照和实际输入；换件只更新点名的原件。

Proves:
- 对同号、指定换号分别复用或更换 front。新旧快照分别核对清空 tags、整表替换 collections、继承 uses 与正文；校验直接前序、当前版、旧输入关系，以及非字典序的两成员各自的来源和不同摘要。仅换件产生登记意图；此处不执行导入。
