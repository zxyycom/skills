### Case RECORD-CLI-REPLACED-ENTRIES-001: 旧入口退场且 show 不允许混用模式

Tests:
- `test:3d6163df1340ebdc30f2a0c9b428a303b0de9553c70bf46d51bac0ac61f93bf2`

Tags:
- `record-rust`

Contract:
- 归入 show 或 batch 的原业务命令没有兼容别名；详情、候选和搜索模式的选项不得冲突。

Proves:
- 两域真实二进制在旧入口及以前合法的 argv 下返回 JSON 用法错误；决策特有的旧 evolve 和 reactivate 同样拒绝。
- 候选与搜索混用、详情与搜索或分页混用都退出 2，私有根未创建领域目录。
