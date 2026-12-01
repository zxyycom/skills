### Case RESOURCE-EAGLE-FROZEN-PACK-001: 冻结有序图包与原件身份

Tests:
- `test:ee16e3b99fee4949fcca893f0f0cc922c718d545676dcc398ad03581cefb8a0f`

Tags:
- `resource-records`

Contract:
- 冻结图包保留确切成员、顺序及目标摘要；目标原件失配时不发布。

Proves:
- 逆序指定两件成员，回读冻结清单，并在输入 bytes 后续被篡改时检查新图包准备失败且无新增或更新。
