### Case RESOURCE-SUCCESSOR-FROZEN-CORRECTION-001: 新建包后继不重定向旧成员

Tests:
- `test:43f2666a69211389110e6c7f8cc02b1136cf82542c60991d4572f4f217f08b5b`

Tags:
- `resource-records`

Contract:
- 原资源自动换号不重定向包成员；包的后继继承冻结选择，未启用时不替换当前包。

Proves:
- 原资源换号后建立未启用的包后继；两版包均依原顺序指向旧版 front、back 及不同的已知摘要，当前仍为 pack@v1。
