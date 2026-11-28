### Case RESOURCE-BATCH-SOURCE-BOUNDARY-001: 登记源的物理路径与身份

Tests:
- `test:05c3dbe1b233f7bf5dbed96fca9439d127f9b0a0d5637e91be16bedbdb6f2c05`
- `test:85b915c859a4341894b8acd35e08e3928210423d0f33024ee9769de7ae242d91`

Tags:
- `resource-records`

Contract:
- 静态预检与应用仅接受真实路径位于请求源边界内的普通、独立链接文件；应用交给适配器的是核对后的私有暂存原件。

Proves:
- 拒绝上级路径和硬链接，Unix 另查符号链接；用真实源文件模拟身份替换，核对适配器未提交，并验证通过时暂存 bytes、原文件名、摘要与清理。
