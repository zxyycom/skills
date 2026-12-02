### Case RESOURCE-EAGLE-WEB-DISPLAY-WIRE-001: 展示写入使用内置 v2 路由及最小字段集

Tests:
- `test:740233bde4ba03f1b26b7336f28a1cbba6f4fa7aeb9babcd246563cdddadc4d1`

Tags:
- `resource-records`

Contract:
- 内置 Web API 与导入工具的端口、读写方法和响应信封不同；资料展示与仅修名分别限制各自的更新字段。

Proves:
- 不发网络请求，检查实际传输使用的请求构造：GET 和 POST 指向 41595 上对应路径，GET 按确切卡号查询；资料展示正文只有 id、name、annotation，仅修名正文只有 id、name，非 ASCII 值完整。
- 按 JSend 成功信封解出条目，拒绝混入旧工具的 success 布尔信封；完整 HTTP 404 错误信封经帧解析后归为明确拒绝，截断、残缺或矛盾响应不假定写入结果。
