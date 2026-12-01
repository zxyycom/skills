### Case DECISION-SET-RELATIONS-PREFLIGHT-CLEAR-001: set-relations 预检零写入并区分清空与未变化来源

Tests:
- `test:1aea3633b419ada40c82157c5b1d44c848a2f71d8f28f23850b4a273502ea581`
- `test:2d033f93c248543b7e887279526dea7b766521e53b28c1d4276de8e72e7d79de`
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `decision-records`

Contract:
- 关系预检不写入索引；显式清空不同于保留，原本为空的关系集合应识别为 unchanged。

Proves:
- 共享关系规划区分非空来源的清空替换和已空来源的 unchanged。
- 原生决策关系预检产生 replace review 且索引字节不变；提交后再次执行相同关系报告 unchanged。
- 真实 batch 用显式 relations: [] 清空选中来源，review 给出 before/after；索引中该来源关系为空，未选来源仍保留关系且正文逐字节不变。
