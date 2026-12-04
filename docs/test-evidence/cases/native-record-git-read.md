### Case NATIVE-RECORD-GIT-READ-001: Git 可见成员与本地路径字面规则

Tests:
- `test:37c551cfc0caa26b522ffb65f090df543354e9396ece0a6bab52a9cf012b20e7`
- `test:dcfc3ff854c499b6f7a661028d1b96a086dcaa2a0cd6e1e8074068791321dd38`

Tags:
- `record-rust`

Contract:
- 从嵌套工作区读取管理范围时，已跟踪缺失成员不能被丢掉，忽略成员不能被误选；本地和 Git 输出路径分别验证。

Proves:
- 真实 Git 夹具核对嵌套工作区的已跟踪缺失成员与忽略成员；独立路径探针核对本地斜杠转写和 Git 输出拒绝反斜杠。
