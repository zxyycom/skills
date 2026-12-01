### Case RESOURCE-EAGLE-COMPANION-LIFECYCLE-001: 后台伴随插件保持唯一监听并报告中止

Tests:
- `test:3fa1511789d6f72db348e539184d78db92c6fa26cce6b7ee869851df5294a3f9`

Tags:
- `resource-records`

Contract:
- 每个后台插件实例只启动一个信箱监听。监听出错时停止接单，提示先对账再重新加载，避免重发作业。

Proves:
- Node VM 加载实际插件入口和服务，使用临时配置与监听器替身。同时触发两次创建，只启动一个监听器。
- 替身发出错误后，界面提示停止、对账和不要重发；再次创建并退出，监听器仍只启动一次、关闭一次。这是插件回调的离线验证。
