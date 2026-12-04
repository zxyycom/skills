### Case TEST-EVIDENCE-PROJECT-SOURCE-DRIFT-001: 项目生产器拒绝注册期间变更的源输入

Tests:
- `test:c2a600ed835357926f1f283f2d0e052b236708cb1a084c808bddd849e028184b`

Tags:
- `repository-tooling`

Contract:
- 收集前后源指纹必须检测注册期间的源输入漂移。

Proves:
- 将 Git 忽略的源文件强制加入临时仓库索引。调用方传入空的外部索引并开启 Git 跟踪，注册子进程改写该文件后，生产器仍按本仓库的源变化拒绝发布。
