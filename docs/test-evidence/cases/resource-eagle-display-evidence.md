### Case RESOURCE-EAGLE-DISPLAY-EVIDENCE-001: 业务已发布不证明展示完成

Tests:
- `test:4f34b82be25f8ec5dcc4e8e0c512ebd53b6bf249da59900074129d4b46bbf6fd`
- `test:58af3a08f8e2791e512c0649878aa2568d97aa83e5b07b3cb4ccfad82c70bf72`

Tags:
- `resource-records`

Contract:
- 展示证据缺失或矛盾时不得声称展示完成，也不得重复业务写入。

Proves:
- 缺计划或回执卡列表矛盾时结果为 unknown 且 indexPublished 为 true，未重新导入或替换索引；更改请求仍冲突。
