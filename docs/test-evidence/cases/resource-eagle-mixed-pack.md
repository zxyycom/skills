### Case RESOURCE-EAGLE-MIXED-PACK-001: 混合图包保留自有原件及锁定别名

Tests:
- `test:4b435c05a1cd1b5a006a5474519d8d74310eb56b376a7e40cbd2dd25aaae338a`
- `test:51aed16e6861e19aaa4a941ed69e1f813fe571de13cfab52b2dcb5072eca246b`

Tags:
- `resource-records`

Contract:
- 迁移所得固定索引可同版保留自有主文件、成员与锁定别名；别名有自己的确切引用，但只指向摘要匹配的自有原件。

Proves:
- 通过详情和成员图核对两类成员、主文件、指向、角色和摘要；分别精确取件验真，裸版本和原件字节变更拒绝。
- 在有效信封内引入别名与自有成员同名、别名自环、摘要与目标不符，或跨记录复用同一对象却用不同摘要，均拒绝查询且不创建缓存。
