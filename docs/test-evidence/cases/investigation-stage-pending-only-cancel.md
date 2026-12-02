### Case INVESTIGATION-STAGE-PENDING-ONLY-CANCEL-001: 撤销仅 pending 存在的新增

Tests:
- `test:51e2039addb976c9e176869a41e03b5d8e759ba2a589e42606fbc5c044d876e7`

Tags:
- `investigation-report`

Contract:
- all scope 可通过所选 canonical pending 正文定位并撤销仅 pending 存在的新增。

Proves:
- 真实 Git 中正文先新增暂存、工作区删除后以名称选择，pending 正文被移除，未选 pending 内容保持。
