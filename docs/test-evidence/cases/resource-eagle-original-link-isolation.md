### Case RESOURCE-EAGLE-ORIGINAL-LINK-ISOLATION-001: 原件路径不接受中间目录链接

Tests:
- `test:d131e688a6f0f3a2165f66ee3943bd4d11d6ea03082410435ee0ecbfde420ac5`

Tags:
- `resource-records`

Contract:
- 原件服务的本地文件路径不得经过中间目录链接。

Proves:
- 验证直接路径和链接路径实际指向同一个文件。直接调用 `plainPath` 检查经 Windows junction 或 Unix 目录软链接的路径，得到链接或别名拒绝。
