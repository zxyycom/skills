### Case NATIVE-RECORD-MUTATION-RELATIONS-001: 两域关系替换保护正文、索引与未选来源

Tests:
- `test:1aea3633b419ada40c82157c5b1d44c848a2f71d8f28f23850b4a273502ea581`
- `test:59758c545d2e33d467110551fda026160b3f82b9fb3e50faacdc875b96df1369`
- `test:bbbef6bec221c129065217e6601a26d96036fadc60e22c685e8ae6c4796d4e9f`
- `test:bfeb56dfc2efab1323f5d832e4d5c213155437c4bdfd7b2334f716c55a48e279`
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `record-rust`

Contract:
- 关系维护区分保留、清空与分组替换；可以使用已发布前序，不得跳过所选来源的新鲜度校验。

Proves:
- 共享规划区分整体清空、原本已空及未分组时保留旧关系。
- 两域实际事务在前序文件缺失时仍可从其发布事实准备关系，将裁剪后的摘要写入所选来源和索引；决策预检保留索引原字节。
- 调查无变化准备仍复查来源，改动快照字节会报告 `StaleSource`。
