### Case NATIVE-RECORD-AUTHOR-PUBLISH-001: 发布的关系闭合、资源保留和写入失败边界

Tests:
- `test:21f7da8e4df35bd9c4fff9992b99a9eb07bc1c2615d37a091a82963bb01a5ec0`
- `test:3ae20e79ecb0528db65f97b423681e54516150101fadd6365c3c72e11270b948`
- `test:ca78fed5310a77fc8fbc62ee45e295f227239c07e8e91b524a71016a2fc43680`
- `test:cdd381ca2767d63b88354b24db736f19333dfa4793665895f3270f98aa8daf5c`

Tags:
- `record-rust`

Contract:
- 决策发布必须检查拆分闭合，调查发布保留不应改写的资源与来源。

Proves:
- 决策事务仅选一个拆分后继时预检拒绝，原索引字节及旧路径保持；同选两个后继后事务提交，索引和归档路径反映旧前序归档、两后继建立。
- 真实调查 CLI 首次发布含压缩提示的候选时生成正式报告和索引，owner 资源原路径与字节保留。另一调查发布接受已索引但正文非法 UTF-8 的未选依赖，保留该正文及未引用资源字节。
- Unix 决策进程首文件写失败时退出 1，JSON 表示未提交且有诊断，候选正文保留，未创建索引。
