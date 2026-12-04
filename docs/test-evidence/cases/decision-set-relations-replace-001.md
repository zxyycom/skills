### Case DECISION-SET-RELATIONS-REPLACE-001: 分组替换关系并同步发布所选结果

Tests:
- `test:bbbef6bec221c129065217e6601a26d96036fadc60e22c685e8ae6c4796d4e9f`
- `test:f8264139cd816e115baaf81969b5f1e6098c8a23af887c6c0057554b428f4799`

Tags:
- `decision-records`

Contract:
- 分组关系维护按指定组完整替换，不改未分组来源；正式事务更新来源与派生索引。

Proves:
- 共享规划用新目标替换旧目标，未分组来源保留原关系。
- 决策事务以缺少未选前序文件的布局成功提交，将已解析目标和裁剪后的摘要写入索引，所选正文包含新摘要。
