### Case RESOURCE-EAGLE-HTTP-SETTINGS-001: 伴随服务设置区分绑定库和实际监听端口

Tests:
- `test:b611c2b1c4a3b4956cbce05f9decad111047fcc9db5fc6f7ebd77e1ac11a510c`

Tags:
- `resource-records`

Contract:
- CLI 只接受授权库。设置中的实际监听端口用于连接，端口偏好用于保存启动选择。

Proves:
- 设置解析接受无偏好字段的旧格式以及合法的自动和固定偏好，使用实际端口并拒绝畸形设置。异库和 Unicode 路径碰撞均不匹配授权库，Windows 上等效盘符与分隔符拼写仍匹配。
