### Case RESOURCE-EAGLE-TRACE-VERSION-001: 修正版及其预览成员有独立追溯起点

Tests:
- `test:c2449c720b757f43605f0aebf68ff658adf85baa6062bf006db9d25e03a9dfb1`

Tags:
- `resource-records`

Contract:
- 整版默认只从该版本追溯；成员级输入不会混入，直接指向整版的预览仍可反查。

Proves:
- 固定索引同时含确切版本的父边、版本自身输入、预览成员输入以及指向版本的预览。默认正向排除成员输入，显式版本父筛选不混类型。
- `--include-members` 纳入该版的成员输入；精确成员仍只查自身，下游直接预览的目标及深度不变。
