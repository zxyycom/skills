### Case TEST-EVIDENCE-PROJECT-MERGE-001: 项目生产器合并共享注册并保留命令本地实体

Tests:
- `test:7d6df3e6c710af0a41c2d432be5342d0b9dceb724c4b87d84f9cf01b5323a53b`

Tags:
- `repository-tooling`

Contract:
- 不同测试容器注册的相同实体必须合并其 locator 集合；共享循环导入不能使不同源文件中的同名命令本地注册混合。

Proves:
- 两个命令通过共享循环导入发现同一 shared registration 时只形成一个共享实体且保留两个命令 locator，两个源文件中的同名本地注册仍分别形成实体，共计三个。
