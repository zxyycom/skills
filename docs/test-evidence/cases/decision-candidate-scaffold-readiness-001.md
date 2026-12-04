### Case DECISION-CANDIDATE-SCAFFOLD-READINESS-001: 决策候选模板有效不等于正文就绪

Tests:
- `test:88ae748876d431f17b4c3ab9331072c33dc9b093ef8b8f676c1a7fedff55f6eb`

Tags:
- `decision-records`

Contract:
- 结构合法但正文未完成的候选模板不是可发布正文。

Proves:
- 直接正文评估区分空候选模板、完整正文和缺少必需章节的正文；合法空模板的结构通过但未就绪。
