### Case RESOURCE-SUCCESSOR-COPY-ALLOCATOR-001: 只携带库和空缓存可实际续号并保留旧选用

Tests:
- `test:3d620fd07c56693c1fdb7af30f36510305867cc60cc2e33e7d8bbcbe805dd06c`

Tags:
- `resource-records`

Contract:
- 已发布版本、冻结选用、原件和发号状态随整库携带；换机器和空缓存不影响实际续号。

Proves:
- 顺次发布换号换件、同号换件、换号复用和同号复用，五版只导入三份原件。丢弃原 fixture，仅从复制库重建离线条目并用空缓存重绑；用第四份文件预览并实际发布 74@v1。
- 再开适配器按六个确切引用 fetch，逐项比较返回引用、SHA-256 和落盘字节；核对发号上界、当前版、旧标题、直接前序和仍选旧原件的两项冻结成员顺序、目标与摘要。
