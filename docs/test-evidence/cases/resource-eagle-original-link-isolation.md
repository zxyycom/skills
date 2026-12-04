### Case RESOURCE-EAGLE-ORIGINAL-LINK-ISOLATION-001: 原件路径不接受中间目录链接

Tests:
- `test:ac326b5d6da2e252895bf8029cf0467d62638e5149b1d209dfe17bae6d398272`

Tags:
- `resource-records`

Contract:
- 原件服务的路径校验允许普通本地路径，不允许经过中间目录链接。

Proves:
- 验证两条路径实际解析到同一个文件，直接调用 `plainPath`：普通路径通过，包含 Windows junction 或 Unix 目录软链接的路径拒绝。不验证原件打开入口的接线或字节读取。
