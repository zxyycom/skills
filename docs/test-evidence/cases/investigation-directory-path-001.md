### Case INVESTIGATION-DIRECTORY-PATH-001: 共享相对路径拒绝父级路径段

Tests:
- `test:89813b9e1cb9ba0fd40ff077be8d960381971415abca1f131be7acc2cea5ecd7`

Tags:
- `investigation-report`

Contract:
- 共享 `RelativePath` 不允许父路径穿越。

Proves:
- 来源单元验证 `../record` 和 `a/../record` 都被拒绝；该节点并未从调查写命令传入目录参数。
