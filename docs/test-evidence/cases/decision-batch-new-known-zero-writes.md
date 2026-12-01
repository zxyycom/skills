### Case DECISION-BATCH-NEW-KNOWN-ZERO-WRITES-001: 候选身份前置失败明确报告零写入

Tests:
- `test:9ed193718da4926eb8bada5401eef890dbe004d8b75304ea38fa0b16bc56702b`

Tags:
- `decision-records`

Contract:
- 静态校验不依赖当前日期；决策 new 因输入日期不匹配而在启动事务前失败时，报告已知零写入，不混为写入结果未知。

Proves:
- 合结构的旧日期身份请求静态通过，应用时状态为 failed、退出 1；该项 changed 与 committed 为 false，writtenPaths 和 unknownPaths 均为空，私有集合未创建。
