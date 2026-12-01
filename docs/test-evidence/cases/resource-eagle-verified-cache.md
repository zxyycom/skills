### Case RESOURCE-EAGLE-VERIFIED-CACHE-001: Eagle 当前索引副本验真

Tests:
- `test:92f3c519ecdc291d16d032e7e41f10aa7a75705df4a0492892816276675a1637`

Tags:
- `resource-records`

Contract:
- 本地索引副本只由已核验的当前版本替换，当前对象损坏不能回退给旧结果。

Proves:
- 真实文件比较新旧摘要及同一缓存路径；损坏当前索引对象后拒绝查询且不替换已验本机副本。
