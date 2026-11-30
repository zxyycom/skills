### Case RESOURCE-TRACE-EXACT-MAIN-001: 显式主成员与裸版本溯源区分

Tests:
- `test:d4d4da6d4805385dcdd9f4e2fd0bc46a753085781467f97ee173401c253453d9`
- `test:f590369f645c35385d0d93911ef72e51ed30d906857b27199d5130159412fb3d`

Tags:
- `resource-records`

Contract:
- 显式 #main 只遍历主原件，显式具名成员只遍历该成员；裸版本可以汇集版本级与成员级关系。

Proves:
- 对相同的主文件和兄弟成员边分别查询 #main、/mask 和裸版本，核对返回边及 anchor、resolvedAnchor。
- 真实 Markdown CLI 用查询返回的主文件引用反查，只命中该文件的预览边；用整版引用反查能看到兄弟文件的图包成员边。
