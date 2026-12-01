### Case RESOURCE-EAGLE-PACK-REPLAY-001: 冻结图包的重复请求与成员身份

Tests:
- `test:8b7835851f9c4d679d79cad54f08d56d219c6069123f5e34ba0cf605a007d495`

Tags:
- `resource-records`

Contract:
- 同一图包版本允许重送等价的确切成员引用；改变成员目标或顺序须新建版本。

Proves:
- 夹具重送只改变引用分隔符的冻结请求，回读已生效且修订不变；交换成员或将显式主文件改为同字节的整版引用都被拒绝，修订保持原值。
