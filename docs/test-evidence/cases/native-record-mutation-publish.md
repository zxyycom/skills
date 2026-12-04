### Case NATIVE-RECORD-MUTATION-PUBLISH-001: 发布关系选择及决策历史确认

Tests:
- `test:78f3633c1a1a2896873a7f916c2cae66b7dfdcd4343d36993afe4b6206db3a36`
- `test:9109869a5094b2240c8b089cf150f7b372f9c15cbc75693355d687bba15b3242`
- `test:a809c450dba3fcb738012c1de2601f4a028aa32f5cbc041ee5fa0d1ccd04ffdc`
- `test:a97daa69dcfb245f6db5388face050a73befaf5622b5ccf410ee091978e47452`

Tags:
- `record-rust`

Contract:
- 发布可引用本批所选候选，但不能使用未发布目标或绕过前序历史确认。

Proves:
- 候选关系准备区分本批目标及未发布目标；真实 Git 预检对删除已记录前序要求专用确认，明确确认保留未记录修订历史后可实际归档前序并发布索引。
- HEAD 中有来源但无历史索引的真实仓库不被当作空历史。
