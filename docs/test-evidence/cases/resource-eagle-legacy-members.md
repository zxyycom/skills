### Case RESOURCE-EAGLE-LEGACY-MEMBERS-001: 不扩写未声明成员的旧版本

Tests:
- `test:a66002058eaa01e8da8403eb9ff3b738e65678c14e84159f21ccc46ca3023a93`

Tags:
- `resource-records`

Contract:
- 已有版本缺少成员声明不能通过登记变成多文件版本；同一资源仍可登记明确的新版本成员。

Proves:
- 显式准备旧清单后拒绝旧版本成员，Eagle 收件和更新不增加且新 adapter 可见旧修订；登记新版本后只出现新版本的成员。
