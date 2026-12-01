### Case RESOURCE-EAGLE-WEB-DISPLAY-WIRE-001: 展示写入使用内置 v2 路由及最小字段集

Tests:
- `test:740233bde4ba03f1b26b7336f28a1cbba6f4fa7aeb9babcd246563cdddadc4d1`

Tags:
- `resource-records`

Contract:
- 内置 Web API 与导入工具的端口、读写方法和响应信封不同；卡片写入只提交 ID、名称和备注。

Proves:
- 不发网络请求，检查实际传输使用的请求构造：两个 GET 与一个 POST 指向 41595 上对应路径，GET 按确切卡号查询；给更新输入额外标签和文件夹后，线缆正文仍只有 id、name、annotation，非 ASCII 值完整。
- 按 JSend 成功信封解出条目，拒绝混入旧工具的 success 布尔信封。
