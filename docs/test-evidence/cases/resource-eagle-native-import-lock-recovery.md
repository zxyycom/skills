### Case RESOURCE-EAGLE-NATIVE-IMPORT-LOCK-RECOVERY-001: 导入后短锁重获失败仍可对账

Tests:
- `test:3c2ebf5c3cf8d0333a636b10e436a2309396b28d456f1562f83ba53f4772ba33`
- `test:a6a88e8cb5ba77273066dc9850cd4571cf5131eb3c2953f3316adb09085a3b83`

Tags:
- `resource-records`

Contract:
- 独立进程在媒体 I/O 期间占用短锁时，公共 CLI 区分已确认导入和导入未知，不改主索引并保留可恢复的独立回执。

Proves:
- Windows 独立测试子进程执行公共 CLI 参数解析与分派。临时 loopback 上的合成原生服务已导入但断开连接不返回任何 itemId 时，CLI 报导入未知及短锁重获失败，保留无 ID 回执；释放锁后，另一进程先按随导入写入的登记标记查，随后按候选 ID 读取并验真，不再次导入。
- 收到 itemId 并经只读原件服务验真后短锁重获失败，CLI 保留确认结果但不改主索引；展示备注改写后，另一进程仍能按确认回执验真并提交，不再次导入。
