### Case RESOURCE-EAGLE-HTTP-RECEIPTS-001: CLI 本机替换请求与回执分类

Tests:
- `test:5ea59e1aac77115271ad05e78243746f1be5e4ba2be216877ec913eab71b2b36`

Tags:
- `resource-records`

Contract:
- 替换使用独立的带认证 HTTP 请求；响应不能代替读回，只有完整 JSON 明确拒绝才按拒绝处理。

Proves:
- 离线回环对端捕获 POST 路由、Bearer 认证及库、条目、源路径和旧摘要；应用信息与库查询不携带该认证。
- 完整成功或未确认回执、服务端错误、截断及缺少长度的拒绝均为未确认；完整 JSON 的 4xx 被分类为拒绝。
