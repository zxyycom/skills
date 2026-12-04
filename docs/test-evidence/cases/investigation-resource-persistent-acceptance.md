### Case IR-RESOURCE-ACCEPTANCE-001: 资源诊断的接受限定来源、规则和对象

Tests:
- `test:67e9464e8b621f5560a04a4f301882c19363361f501edac89d3e035b5b014efd`
- `test:6c3a657dfa4d3629495fec64043f1003563d0fde91bac21f89cf9b682b9608fb`

Tags:
- `investigation-report`
- `record-rust`

Contract:
- 已复核的诊断只对匹配的实际来源、规则、对象有效；相对根以定义接受规则的配置层解析。

Proves:
- 扫描对指定来源及目标或完整副本组接受并保留理由，不跨到另一来源，也不吞掉不匹配的诊断。
- 本地层声明的相对根按该层解析；不相关本地覆盖保留项目层已定义规则的根，空列表清除继承的规则。
