### Case RECORD-SET-RELATIONS-CLI-CLASSIFICATION-001: 关系分组的参数错误分类

Tests:
- `test:0e7e3c0ff3418a767f63bff95d5fffe0ae68234f8fb53c2a967df758a54a76bf`
- `test:ed550800195ab513425394ec298940cce32c7887539e8ea418d36af005a3e843`

Tags:
- `decision-records`

Contract:
- set-relations 的 sources 非空，同一来源不得重复，各来源必须提供关系列表且目标不可重复。

Proves:
- 决策请求解码拒绝空 sources、重复来源与目标、缺少 relations 及错域类型。
- 真实两域 batch 对晚项缺少 relations 的请求返回退出 2、invalid-request 且前项未写入；不声称所有分组错误都逐一通过 CLI 进程验证。
