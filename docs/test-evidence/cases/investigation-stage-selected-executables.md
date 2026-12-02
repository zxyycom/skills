### Case INVESTIGATION-STAGE-SELECTED-EXECUTABLES-001: 暂存修改保留可执行资源表示

Tests:
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`
- `version-control`

Contract:
- 选择暂存更新资源时保留适用的 Git 可执行表示与当前内容。

Proves:
- core.filemode=false 的真实 domain 操作更新已暂存可执行资源字节并保持 pending 模式 100755。
