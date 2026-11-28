### Case RESOURCE-EXACT-FETCH-001: 确切文件与缓存验真

Tests:
- `test:0beda19d20ecca9e896ea246d9a0fe881b35c7ecc4698a3f84f86ac983f0c6af`

Tags:
- `resource-records`

Contract:
- 取件按确切引用解析；来源、指纹和本机缓存必须可信，不覆盖已损坏副本。

Proves:
- 真实进程取合成 bytes，经成员别名复用缓存；拒绝无确切成员、参数形状错误、硬链接、源卡过期、原件或缓存摘要错误，并检查拒绝后缓存。
