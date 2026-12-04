### Case DR-INDEX-PAYLOAD-PRESERVATION-001: Index scope 合成保留未选 pending 投影

Tests:
- `test:f33c933c17e5acde3da6af37c9c3527783cd4d574dad9ba15d7bc4d4d59a9150`

Tags:
- `decision-records`

Contract:
- Index scope 合成时仅更新所选记录的索引投影及来源版本。

Proves:
- 共享索引合成单元验证所选新增、更新、删除，并保留未选 pending 投影和来源版本；已从 pending 删除但仍在工作区的未选记录也不会恢复。
