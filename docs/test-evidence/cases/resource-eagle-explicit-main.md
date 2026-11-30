### Case RESOURCE-EAGLE-EXPLICIT-MAIN-001: Eagle 读写保留显式主文件端点

Tests:
- `test:8bd8dd4105198ef7f119879382105332b50777808725586a0860881f395fffd1`
- `test:ca1f8beb3d8f9f3664909b0dbc5aa98849d94eb42896561db5a1726f9ea6a777`

Tags:
- `resource-records`

Contract:
- 查询投影与写后回读应区分显式主文件和整版；分隔符差异不改变端点。

Proves:
- 投影夹具核对旧拼写、主文件、整版、普通成员和图包指向；编辑夹具从固定索引读回明确主文件，重复添加同一确切端点不改变索引修订，将整版目标改为主文件后回读有区别。
