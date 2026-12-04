### Case DECISION-SET-RELATIONS-PREFLIGHT-CLEAR-001: 关系预检不改索引，规划区分清空与未变化

Tests:
- `test:1aea3633b419ada40c82157c5b1d44c848a2f71d8f28f23850b4a273502ea581`
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `decision-records`

Contract:
- 关系预检不持久化；显式清空非空关系不同于原本已空。

Proves:
- 共享关系规划将非空关系清空归为替换，已空关系归为未变化。
- 原生决策关系预检返回 `Replace` review，索引保持原字节。
