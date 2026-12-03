### Case RESOURCE-EAGLE-FIXED-READBACK-001: 固定 ID 换版的摘要与新旧快照

Tests:
- `test:853f8f53aa052accd08e21e3dfcab1f863fe4c134a87bccc071ba621e2255db1`
- `test:9a3df513f0db086af427fd6a9d3f43967dd9c0e42172fdf76e33a01ec45d4205`
- `test:e4e03274e33db0ca6f032519b537fc373925cc0070926ab8c726a223728110e3`

Tags:
- `resource-records`

Contract:
- 固定 ID 换版丢失回执后，按同 ID 回读完整预期修订。与候选整文件摘要匹配时确认当前字节，摘要不同则保持 unknown。

Proves:
- transport 模拟保存后丢回执且夹有坏旧候选：新适配器从同 ID 读到新标签和新摘要，旧快照保留旧标签，重用旧计划被拒绝；恰好一次替换，没有导入或元数据更新。
- 登记后实测两类假阳性：预期索引多一个换行、实际索引完整合法但把原对象改绑为同键同名同字节的另一 ID。两者均 `unknown` 并停后项；丢回执但按 ID 回读的实际字节恰等于提交的原对象修订，才 `applied` 并继续。
- Windows CLI 经 loopback 插件替换固定条目，SDK 替身保存后断开响应。sync 报告 unknown。随后两次 restore 各读取一次原条目：第三种摘要保留 unknown，候选摘要匹配时恢复本地索引。两次对账均未增加 SDK 替换次数。
