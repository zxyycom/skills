### Case RESOURCE-SUCCESSOR-DISPLAY-REPLAY-001: 已发布后的补展示不得借用其他请求授权

Tests:
- `test:6dcc743a66806d8c51a2e2678bef560c340b9c670242437b9570fa24880c8b7e`
- `test:bb507660d57e127fa6dc3acf00fb2463c5d7869d7d4884aeb9c64c3ec6b64b9e`

Tags:
- `resource-records`

Contract:
- 只有正确请求可补它已发布但未完成的展示。预览或仅对账不能写；合法重试也不能再次导入或重写索引。

Proves:
- 预览无写入；首次更新未保存，报告 unknown、已发布与待补卡 ID，仅一次尝试。用原摘要重试后卡名修复，未增加 Add 或固定索引替换。
- 在同卡建立二版并令其展示失败后，重交一版请求不追加 Web 更新、导入或索引替换，卡名仍为一版；重交二版请求只补一次更新。
