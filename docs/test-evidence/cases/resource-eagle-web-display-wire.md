### Case RESOURCE-EAGLE-WEB-DISPLAY-WIRE-001: 展示使用内置 v2 路由和响应语义

Tests:
- `test:dd0372e81cabf697fc1071be4867928e9243798ac22bee9104309a980fdb3487`

Tags:
- `resource-records`

Contract:
- 内置 Web API 与导入工具的端口、读写方法和响应信封不同；仅修名不请求改备注或标签。

Proves:
- 请求构造器把库信息、确切卡号读取和更新映射到 41595 上的 v2 GET／POST 路径；仅修名的 JSON 只含 id 和 name。
- JSend 成功信封能解出条目，旧工具的 success 布尔信封不能。已解码的 404／明确错误归为拒绝，残缺信封或矛盾状态不确认写入；不运行网络和 HTTP 帧解析。
