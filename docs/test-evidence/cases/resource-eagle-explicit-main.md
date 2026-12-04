### Case RESOURCE-EAGLE-EXPLICIT-MAIN-001: Eagle 关系投影保留显式主文件端点

Tests:
- `test:ca1f8beb3d8f9f3664909b0dbc5aa98849d94eb42896561db5a1726f9ea6a777`

Tags:
- `resource-records`

Contract:
- 关系投影区分显式主文件与整版；分隔符差异不改变端点。

Proves:
- 断言四条边的完整端点：主文件和普通成员可互相引用，整版到普通成员保有不同源端点，冻结图包成员仍指向显式主文件；旧写法 `#main` 投影为 `/main`。
