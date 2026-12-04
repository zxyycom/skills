### Case DR-LOCAL-HISTORY-BASELINE-001: 历史索引缺失不得掩盖 HEAD 来源

Tests:
- `test:a809c450dba3fcb738012c1de2601f4a028aa32f5cbc041ee5fa0d1ccd04ffdc`

Tags:
- `decision-records`

Contract:
- 已提交来源缺少可信索引不能被当作空历史。

Proves:
- 真实仓库只提交了决策来源，未提交决策索引；捕获其记录历史返回 `MissingIndexWithSources`，而非可继续的空历史。
