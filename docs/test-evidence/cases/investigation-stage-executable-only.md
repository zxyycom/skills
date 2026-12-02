### Case INVESTIGATION-STAGE-EXECUTABLE-ONLY-001: 仅执行位变化参与暂存结果

Tests:
- `test:81b4a71435a8139f928f7675b1326de1f1c4fecf5b1ddc5f773f225aaff54504`
- `test:953d83051da93886e52a2e3cc5c53290c14b0cc009015b9713328aacd3aa5cff`

Tags:
- `investigation-report`
- `version-control`

Contract:
- 启用 core.filemode 时，选中资源仅执行位变化也须进入 pending，重复相同暂存无变化。

Proves:
- Unix 真实 Git 发布节点验证同一内容只改变执行位会更新 pending，二次发布无变化；独立 IR domain 节点验证 core.filemode=false 时暂存新资源字节并保持 pending 的 100755 表示。
