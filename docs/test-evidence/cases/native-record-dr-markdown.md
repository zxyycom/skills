### Case NATIVE-RECORD-DR-MARKDOWN-001: 决策文档的就绪与局部改写

Tests:
- `test:1562e0ec86731ee6252e448882419a3cdcb464f96d79214ba4414bb54f792569`
- `test:803cb8f953fbf88a02ba8002a51cc15ab8716e65724a77aae069874803417cf4`
- `test:88ae748876d431f17b4c3ab9331072c33dc9b093ef8b8f676c1a7fedff55f6eb`
- `test:899090ac4f015181f960b698128ed29e37107ef542c91a1ba1951718825f07c9`
- `test:cfe2e3f8139b0001d41c7d3db8def7a633b6ec7780a8227a5fe058d13253538b`
- `test:f15ffdfd5c30b7a975b87a32dc4ee4c006d30d4e4f15b99a905466972c9815bc`

Tags:
- `record-rust`

Contract:
- 候选可保留未完成模板；改元数据或关系不得破坏未选 Markdown/YAML 字节。

Proves:
- 固定文档区分候选模板、已建立正文及其路径校验。
- 块式与 flow 样式改写真正核对 BOM、CRLF、注释、未选锚点或正文；带引号逗号的 flow 关系改 ID 后仍可解析，修改被其他字段引用的锚点则拒绝。
