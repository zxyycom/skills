### Case RESOURCE-EAGLE-UNPUBLISHED-WRITE-001: Eagle 对象与索引发布故障

Tests:
- `test:0554daeee7cd5947c2add016926748d028ef79de99975ae792002d40959cccff`
- `test:3c36bf919197d430394537f8cbede8e89ce45edbd021b7d13746a5becd4f43de`

Tags:
- `resource-records`

Contract:
- 导入对象不等于已发布；当前指针未更新时旧修订仍读，存在未决对象或索引时不能盲目重试。

Proves:
- 分别模拟写后丢导入回执与指针替换前中断；重开检查旧视图、Unknown 和未发布对象或索引证据，并检查重试未重复创建。
