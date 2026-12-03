### Case RESOURCE-EAGLE-FIXED-READBACK-001: 固定 ID 换版的摘要与新旧快照

Tests:
- `test:853f8f53aa052accd08e21e3dfcab1f863fe4c134a87bccc071ba621e2255db1`
- `test:9a3df513f0db086af427fd6a9d3f43967dd9c0e42172fdf76e33a01ec45d4205`

Tags:
- `resource-records`

Contract:
- 当前显式发布结果未知时，按同库同 ID 回读完整候选字节，摘要不同保持未知，不重发。历史固定项写入替身同样按绑定 ID 回读，但不是当前正常发布的确认路径。

Proves:
- 旧固定项的测试专用替换替身保存后丢回执，旁置坏候选。新适配器只读绑定 ID，取得新标签及整文件摘要，旧快照仍返回旧标签，且旧计划不能重用；不证明当前 CLI 启用了旧写传输。
- Windows CLI 经 loopback 插件及 SDK 替身模拟保存后失联：`sync` 报告未知，`restore` 读到第三种摘要也保持未知；读回候选字节后才恢复本地。两次对账都不再调用替换，不是真实 Eagle 环境的证明。
