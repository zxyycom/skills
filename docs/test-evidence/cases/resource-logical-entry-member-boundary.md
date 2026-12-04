### Case RESOURCE-LOGICAL-ENTRY-MEMBER-001: 逻辑入口不是确切成员或用途选择目标

Tests:
- `test:dbd600dd58eb2382c3085b15bfb0d573c8eed20d7e25a8374ba69a75d03145f9`

Tags:
- `resource-records`

Contract:
- 用途选择可指定整逻辑版本，不能把其导航入口的路径尾段冒充文件成员。

Proves:
- 合法集合选定逻辑版本并回读该选择；仅给该选择增加入口路径尾段作为 member 后，同步拒绝并定位选择槽位。
