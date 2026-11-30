### Case RESOURCE-EAGLE-COMPANION-LIFECYCLE-001: 后台伴随插件保持唯一监听并报告中止

Tests:
- `test:3fa1511789d6f72db348e539184d78db92c6fa26cce6b7ee869851df5294a3f9`

Tags:
- `resource-records`

Contract:
- 同一后台插件实例不能重复启动信箱监听；监听异常后停止并提示对账，不自动重发作业。

Proves:
- Node VM 执行实际插件入口与服务，使用合成独立配置及 watcher 替身；重入只产生一个监听，注入 watcher error 后只关闭一次、显示停止及不要重发，随后重复创建和退出不重启监听。不证明 Eagle 实际加载或操作系统触发 watcher error 的条件。
