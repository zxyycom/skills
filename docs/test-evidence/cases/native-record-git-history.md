### Case NATIVE-RECORD-GIT-HISTORY-001: 缺失历史索引的 stage 安全边界

Tests:
- `test:48dd7243cccbdd9bf7e2246a9444ae0520bde5c35afc0a835673d6d94dc9e791`
- `test:8e9f09c73aaa7c1d5316cc2b8583a841731b32c11cb76be65edfddeb31a877cf`

Tags:
- `record-rust`

Contract:
- 缺失历史索引不能被默认为空历史，只有可证明为空的 namespace 才能继续。

Proves:
- 真实提交下，有正式或歧义成员却缺历史索引时拒绝且 pending 不变；逻辑验证歧义、正式及不属于历史命名空间的候选路径。
