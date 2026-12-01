### Case RESOURCE-SUCCESSOR-LEGACY-NOTE-001: 五字段旧备注升级不虚构登记元数据

Tests:
- `test:cacfda9adeb395bdc8370fa81d7ab4aec1f84d32f67fe5cdbbeca4eba2cb995c`

Tags:
- `resource-records`

Contract:
- 缺文件名和登记键标签的旧卡可以在保留原始身份证据的条件下新增版本展示。

Proves:
- 通过隔离的 Web API 替身同步后核对原标签、五个旧字段和新版本列表；事后人为添加登记键标签，回读校验拒绝。
