### Case RESOURCE-EAGLE-ORIGINAL-READS-001: 原件流和缓存只在绑定及验真后成功

Tests:
- `test:762bb511eca55f59b68e32d784bd20b97a44db283876cee90da3dc284267f2eb`
- `test:ba86489d74d280eebb1baa7ec266f8e5cf4d96ca884a29c9c0d18a3707a750fe`
- `test:e60b558dd89c11075d154417d1afd36e2d93c6462851e3694d0d05834dcc4474`
- `test:f4521de49ff0bf23201f07c89ac6749cf4dbc23777a9631f50863e5e8477cd1b`

Tags:
- `resource-records`

Contract:
- 只向本机伴随插件请求会话绑定库的指定条目；验证响应长度、安全原名和会话代次。适用时验证完整摘要，再发布库外副本或解释索引；缓存命中不请求 Eagle 原件。

Proves:
- 合成 HTTP 端校验路径、请求字段和 UTF-8 原名；拒绝非二进制契约、畸形边界、异库、截断、超长和已失效会话。
- Windows 原生 CLI 连接合成 SDK 和私有设置，验证冷取件、离线热缓存、损坏及异库隔离（包括 NTFS 上物理不同但 Unicode 小写相同的库）、拒绝设置硬链接和流失败不发布；固定副本检查、错误摘要诊断、迁移预览、恢复、pack 和后继只向 SDK 读取预期 ID，未调用 SDK 写操作。
- 预置未决回执从固定 ID 独立读回；第三个摘要保留候选和回执，匹配候选才确认并恢复本地主 JSON，不重放替换。
