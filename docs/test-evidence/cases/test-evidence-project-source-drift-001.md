### Case TEST-EVIDENCE-PROJECT-SOURCE-DRIFT-001: 项目生产器拒绝注册期间变更的源输入

Tests:
- `test:c2a600ed835357926f1f283f2d0e052b236708cb1a084c808bddd849e028184b`

Tags:
- `repository-tooling`

Contract:
- 收集前后源指纹必须检测注册期间的源输入漂移。

Proves:
- 将被忽略的源文件暂存到夹具索引，再让 CLI 继承外部索引和 Git 跟踪设置。注册期间源文件确实被改写；CLI 退出 1 并报告输入变化，标准输出为空，目标快照未生成。
