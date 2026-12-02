### Case INVESTIGATION-STAGE-SCOPE-ALL-001: all scope 写入索引投影报告及 owner 树

Tests:
- `test:51e2039addb976c9e176869a41e03b5d8e759ba2a589e42606fbc5c044d876e7`

Tags:
- `investigation-report`

Contract:
- all scope 暂存所选报告、受管理资源及所选索引投影，保留未选 pending。

Proves:
- 真实 all 在工作区资源根缺失时删除已选旧资源，暂存当前报告和移除资源声明后的新索引投影，同时保留未选 pending。
