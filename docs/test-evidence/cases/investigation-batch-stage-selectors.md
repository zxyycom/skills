### Case INVESTIGATION-BATCH-STAGE-SELECTORS-001: 整批暂存选择保留身份解析义务

Tests:
- `test:31264316906f2dd22939b5f1f81b75fb4ad55c79f7ef3fe06d41dfcb134f5fbb`
- `test:51e2039addb976c9e176869a41e03b5d8e759ba2a589e42606fbc5c044d876e7`

Tags:
- `investigation-report`

Contract:
- 调查暂存可按名称定位 pending-only 日期身份；日期 ID 与名称歧义遵循共享 selector 规则。

Proves:
- 真实 Git 的 all scope 按名称选择并撤销只在 pending 中存在的报告，操作结果返回该报告的日期 ID。
- 共享选择器逻辑验证日期 ID 的 .md 后缀不区分大小写，以及同名歧义与缺失日期 ID。
