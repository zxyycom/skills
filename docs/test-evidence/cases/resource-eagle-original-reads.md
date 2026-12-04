### Case RESOURCE-EAGLE-ORIGINAL-READS-001: 原件流客户端验证绑定库和响应

Tests:
- `test:4635688ed65b6356d21c335385851246d0d89600ed7d9a629f9eba2aaf7e986c`
- `test:762bb511eca55f59b68e32d784bd20b97a44db283876cee90da3dc284267f2eb`
- `test:ba86489d74d280eebb1baa7ec266f8e5cf4d96ca884a29c9c0d18a3707a750fe`

Tags:
- `resource-records`

Contract:
- 只向本机伴随插件请求会话绑定库的指定条目；验证响应长度、安全原名和会话代次。

Proves:
- 回环对端在握手的同一连接上收到仅包含库路径与条目 ID 的 POST，核对 Host、Bearer 和无 Origin。客户端解析 UTF-8 原名，完整读取非空和零字节原件。截断、超长或零字节读完前撤销会话时无法得到成功 EOF。
- 响应头解析层拒绝非二进制类型、编码、歧义长度和不安全原名。
