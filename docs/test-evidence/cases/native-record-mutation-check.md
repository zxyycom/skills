### Case NATIVE-RECORD-MUTATION-CHECK-001: 来源检查比较投影并诚实报告部分覆盖

Tests:
- `test:598319a3c78139f391e1d8e39eb9a5ec6b21ce7e6c9d0e998886104d3ab04986`
- `test:64a7128e1db0ce1e1ea3ff99392c661d1b996b1530553e65c52b150971f4d658`
- `test:9fce3c04922a6c38202fdeb907eae7cc944be4d67bb9a8f16ef09aea075289c4`
- `test:aa8b51aa7b298b7f3ee8cf34bcacab13bd0e40dd32b4f91e483e9d9c585d020e`
- `test:ae42ded23d29f2af769d620f3edcda11d54a8d40e8f3ab7902350380ed51de59`
- `test:f305d1446702243fdb39186c40af0f8221d5bc2bdc605fc0da5ab58834fa4f48`

Tags:
- `record-rust`

Contract:
- 完整检查应比较真实源投影；局部检查不能误读未选正文，资源有效性与覆盖应如实报告。

Proves:
- 决策或调查索引投影与源不符时检查拒绝；调查两个坏来源聚合为两条诊断，且标注未核索引。
- 调查局部检查在缺索引或旧位置错误时找到当前报告，不因未选正文坏编码失败；所选坏正文与重复身份分别报编码及重复错误。
- 真实资源缺失或同名目录令检查拒绝，恢复普通文件后通过；另有普通未引用资源告警。
