### Case RESOURCE-BATCH-TITLE-INPUT-001: YAML 标题输入

Tests:
- `test:500be89342bec7cfb50f63390d7344f731954ffb129bd4aa16c93cfa7352f3ff`

Tags:
- `resource-records`

Contract:
- 登记的标题独立于源文件名；标题前置值和写入值须符合请求约束。

Proves:
- 解析并预检具有不同原文件名、旧标题、新标题的输入，拒绝空白、非文本与缺失前置字段。
