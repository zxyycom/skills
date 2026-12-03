### Case RESOURCE-EAGLE-NATIVE-IMPORT-LOCK-RECOVERY-001: 导入后短锁重获失败仍可对账

Tests:
- `test:3c2ebf5c3cf8d0333a636b10e436a2309396b28d456f1562f83ba53f4772ba33`
- `test:a6a88e8cb5ba77273066dc9850cd4571cf5131eb3c2953f3316adb09085a3b83`

Tags:
- `resource-records`

Contract:
- 独立进程在媒体 I/O 期间占用短锁时，公共 CLI 区分已确认导入和导入未知，不改主索引并保留可恢复的独立回执。

Proves:
- Windows 独立测试子进程执行公共 CLI 参数解析与分派。合成原生服务已导入但断开连接、没有返回条目 ID 时，CLI 报导入未知及短锁重获失败。释放锁并令同一条目暂不可发现后，新进程仍报未知、未提交且不重导；条目重现时，按登记标记查找、按候选 ID 验真后才提交。
- 收到 itemId 并经只读原件服务验真后短锁重获失败，CLI 保留确认结果但不改主索引；展示备注改写后，另一进程仍能按确认回执验真并提交，不再次导入。
