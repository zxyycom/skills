### Case RESOURCE-EAGLE-COMPANION-BATCH-001: 索引替换被拒时暂停批次，恢复后复用原导入

Tests:
- `test:8b76c2eff29678eaa6bb43630f2144d5afe2820ee16a7c11428f715e00b7dc8d`

Tags:
- `resource-records`

Contract:
- 登记未发布时停止后续项并保留未发布对象证据；恢复后继续同一请求，不重复导入。

Proves:
- 离线替换被拒时，第二项未执行，证据保留 CREATED-1，独立读端未找到登记，导入计数为一。
- 恢复后重送原批次，索引字节更新，独立读端能读到原标签和一条关系，导入计数仍为一；不验证旧信箱接线。
