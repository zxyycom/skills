### Case RESOURCE-EAGLE-DISPLAY-LEGACY-READ-001: 旧展示状态不妨碍业务读取

Tests:
- `test:22f9d854a208eae26c9da782c45a486aef59f82fe435198ff154a2d3f75b2c61`
- `test:fc75c62401e1bebc2854c135f1acb21bde3560a55b303a44238fba9924779378`

Tags:
- `resource-records`

Contract:
- 业务读取与仅修名不证明目标卡的历史展示已完成。

Proves:
- 缺少目标历史计划时业务仍可读、仅名称修复不改变索引；空、旧式或缺失无关展示状态不阻断业务读取及名称修复。
