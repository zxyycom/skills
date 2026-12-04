### Case RESOURCE-EAGLE-ORIGINAL-READS-001: 原件流客户端验证绑定库和响应

Tests:
- `test:762bb511eca55f59b68e32d784bd20b97a44db283876cee90da3dc284267f2eb`
- `test:ba86489d74d280eebb1baa7ec266f8e5cf4d96ca884a29c9c0d18a3707a750fe`
- `test:f4521de49ff0bf23201f07c89ac6749cf4dbc23777a9631f50863e5e8477cd1b`

Tags:
- `resource-records`

Contract:
- 只向本机伴随插件请求会话绑定库的指定条目；验证响应长度、安全原名和会话代次。

Proves:
- 回环对端实际收到只包含库路径与条目 ID 的 POST，核对 Host、Bearer 及没有 Origin；客户端解析 UTF-8 原名、返回声明长度及原件字节，截断、超长或会话撤销后不报告成功 EOF。独立的响应头与会话输入样例拒绝非二进制类型、编码、歧义长度、重定向、不安全原名与异库。
