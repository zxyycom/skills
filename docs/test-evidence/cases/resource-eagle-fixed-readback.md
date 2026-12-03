### Case RESOURCE-EAGLE-FIXED-READBACK-001: 固定 ID 换版的摘要与新旧快照

Tests:
- `test:9a3df513f0db086af427fd6a9d3f43967dd9c0e42172fdf76e33a01ec45d4205`
- `test:e4e03274e33db0ca6f032519b537fc373925cc0070926ab8c726a223728110e3`
- `test:fbd739c23ba865bfcae4ea776c2c124e002e4b09a8a29234beea9e78126779b7`

Tags:
- `resource-records`

Contract:
- 固定 ID 换版须按同 ID 回读完整预期修订；语义等价不能替代整文件摘要，不依赖旧候选或完整回执。

Proves:
- transport 模拟保存后丢回执且夹有坏旧候选：新适配器从同 ID 读到新标签和新摘要，旧快照保留旧标签，重用旧计划被拒绝；恰好一次替换，没有导入或元数据更新。
- 登记后实测两类假阳性：预期索引多一个换行、实际索引完整合法但把原对象改绑为同键同名同字节的另一 ID。两者均 `unknown` 并停后项；丢回执但按 ID 回读的实际字节恰等于提交的原对象修订，才 `applied` 并继续。
- Windows 离线回环对端核对固定 ID 和旧摘要、保存替换文件后断开且不返回 HTTP 回执；CLI 确认登记已应用，独立读端找到登记，监听端没有收到第二次连接。
