### Case RESOURCE-EAGLE-VERIFIED-CACHE-001: Eagle 有效固定索引替换本地缓存

Tests:
- `test:92f3c519ecdc291d16d032e7e41f10aa7a75705df4a0492892816276675a1637`

Tags:
- `resource-records`

Contract:
- 当前固定索引更新为另一个有效版本后，重新读取应使用新版本，并替换同一路径下的本地缓存。

Proves:
- 用两个独立准备的有效固定索引文件，核对同一路径的缓存由旧文件原字节换为新文件原字节，读取结果给出新文件的标题和摘要。
