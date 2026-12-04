### Case INVESTIGATION-STAGE-EXECUTABLE-ONLY-001: 选中资源仅执行位变化也纳入 pending

Tests:
- `test:81b4a71435a8139f928f7675b1326de1f1c4fecf5b1ddc5f773f225aaff54504`

Tags:
- `investigation-report`
- `version-control`

Contract:
- 启用 core.filemode 时，选中资源仅执行位变化也须进入 pending；同一更新重复发布没有变化。

Proves:
- Unix 夹具调用共享 Git 发布后，用 `git ls-files --stage` 回读实际 index：所选项模式从 `100644` 变为 `100755`，blob OID 不变；重复发布返回无变化。
