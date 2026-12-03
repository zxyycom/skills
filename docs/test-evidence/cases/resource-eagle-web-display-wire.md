### Case RESOURCE-EAGLE-WEB-DISPLAY-WIRE-001: 展示写入使用内置 v2 路由及最小字段集

Tests:
- `test:dd0372e81cabf697fc1071be4867928e9243798ac22bee9104309a980fdb3487`

Tags:
- `resource-records`

Contract:
- 内置 Web API 与导入工具的端口、读写方法和响应信封不同；元数据请求只提交明确提供且允许更新的字段。

Proves:
- 不发网络请求，检查实际传输使用的请求构造：GET 和 POST 指向 41595 上对应路径，GET 按确切卡号查询；提供名称及注释时正文仅含 id、name、annotation，仅修名时正文仅含 id、name，非 ASCII 值完整，额外提供的文件夹字段不发送。
- 按 JSend 成功信封解出条目，拒绝混入旧工具的 success 布尔信封；完整 HTTP 404 错误信封经帧解析后归为明确拒绝，截断、残缺或矛盾响应不假定写入结果。
