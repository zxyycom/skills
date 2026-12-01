### Case RESOURCE-TRACE-EXACT-MAIN-001: 显式主成员与裸版本溯源区分

Tests:
- `test:d4d4da6d4805385dcdd9f4e2fd0bc46a753085781467f97ee173401c253453d9`
- `test:f590369f645c35385d0d93911ef72e51ed30d906857b27199d5130159412fb3d`

Tags:
- `resource-records`

Contract:
- 显式 #main 只遍历主原件，显式具名成员只遍历该成员；裸版本仅在显式使用 `--include-members` 时汇集该版成员关系。

Proves:
- 对相同的主文件与兄弟成员边分别查询 #main、/mask 和裸版本，核对返回边及 anchor、resolvedAnchor，并对照显式展开。
- 真实 Markdown CLI 用查询返回的主文件引用反查只命中该文件的预览边；裸版本默认不命中成员边，显式展开才查到兄弟文件的图包成员边。
