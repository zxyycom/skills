### Case RESOURCE-SUCCESSOR-MEMBER-READ-001: 部分换件保持兄弟成员的顺序和来源

Tests:
- `test:16bf02c87043bbcbec4e8dc0befb54feb5cf075c311ddfaf951ef33d8e8bc638`

Tags:
- `resource-records`

Contract:
- 多原件后继只替换指定成员，其余成员的原端点仍可追溯。

Proves:
- 前后两版分别引用不同 mask 和同一 aux；详情保持 main、mask、aux 顺序，成员证据仅有旧 aux。新版两个确切引用分别取出 MASK2、AUX 的字节及摘要。
