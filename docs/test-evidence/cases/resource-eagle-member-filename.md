### Case RESOURCE-EAGLE-MEMBER-FILENAME-001: 成员文件名命中确切引用

Tests:
- `test:2083ff7bb0181ba19adfbb8123814aa425bbc5b3d875243104d5e8f08c7a0fe1`

Tags:
- `resource-records`

Contract:
- 同版主文件和独立的具名成员各自可由原文件名找到，不按相同内容摘要丢失成员命中。

Proves:
- 直接预置固定 v2 索引：主文件与具名成员的登记摘要相同，原件 ID 和文件名各不相同。查询任一 basename，只以 `filename` 为依据命中该文件的确切引用。
