### Case TEST-EVIDENCE-PROJECT-SOURCE-DRIFT-001: 项目生产器拒绝注册期间变更的源输入

Tests:
- `test:c2a600ed835357926f1f283f2d0e052b236708cb1a084c808bddd849e028184b`

Tags:
- `repository-tooling`

Contract:
- 收集前后源指纹必须检测注册期间的源输入漂移。

Proves:
- 将 `scripts/source-input.ts` 加入临时仓库的索引，确认 `--cached` 命中而 `--others` 不命中。即使调用方指定不同的临时 `GIT_INDEX_FILE`，注册期间修改该文件的工作树内容仍触发源漂移，生产器拒绝发布快照。
