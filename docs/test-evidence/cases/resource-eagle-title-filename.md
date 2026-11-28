### Case RESOURCE-EAGLE-TITLE-FILENAME-001: Eagle 发现区分标题和原文件名

Tests:
- `test:f8c84be84f99c8b9443a5d57970ed61c12d9ce6a30bd2d664ee3e4bc0e02b065`

Tags:
- `resource-records`

Contract:
- 登记和修改标题不改变确切文件名、定位和摘要，搜索明确命中依据。

Proves:
- 公开 YAML 应用后用两个不等价的词读取当前索引；改标题后验证旧词不再命中、新词命中且文件名仍可独立命中。
