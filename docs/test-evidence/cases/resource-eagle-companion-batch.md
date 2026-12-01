### Case RESOURCE-EAGLE-COMPANION-BATCH-001: 固定索引后台服务的单向写入与未发布登记

Tests:
- `test:33d360179100cdf882792f0b7d5ad86fb77ea60c77f2aef71a9410f066f0d805`
- `test:f14822e23b903b3885a7de7d51b544e177da4f6e5b4ad63b3cd304599b616a58`

Tags:
- `resource-records`

Contract:
- 一次换版只发一个请求；不以探测、SDK 返回或信箱回执代替同 ID 的实际读回。未能确认时保留部分生效证据，停止后续项。

Proves:
- Rust 经真实目录通知交给接收时钟慢 250 毫秒的 Node 插件；Eagle 替身登记并改标签，只替换固定 ID 两次，原件只导入一次。重开适配器回读标签及整文件摘要。
- 未启动插件时，CLI 返回未知和已导入对象 ID，不执行第二项，索引未变且临时请求已撤走。启动插件后只补办第一项：复用原图，只替换一次索引，独立回读保留原始标签；未执行的改标签项没有被重放。
