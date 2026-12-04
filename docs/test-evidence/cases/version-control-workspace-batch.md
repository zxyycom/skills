### Case VERSION-CONTROL-WORKSPACE-BATCH-001: 批量工作区读取共享一次新鲜表示依据

Tests:
- `test:2fcefd70b1f2cb6c7ae517a1e8108da8b9f644937eb69b10045e7c57fe8db449`

Tags:
- `version-control`

Contract:
- 批量读取显式路径时，先去重，再按 `core.fileMode` 判定文件是否可执行：`true` 取工作区权限，`false` 取 Git 索引。空或全缺失的路径集合返回空结果。

Proves:
- 工作区脚本是普通文件，索引中的同一路径标为可执行。`true` 时读为普通文件，`false` 时读为可执行文件。两种策略均返回预期字节并省略缺失文件。
- Git 跟踪显示每批只读取一次配置，`false` 时只调用一次 `ls-files`。空或全缺失的输入不调用 Git。
