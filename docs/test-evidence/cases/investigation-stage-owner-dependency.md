### Case INVESTIGATION-STAGE-OWNER-DEPENDENCY-001: 调查全量范围暂存拒绝未选 owner 的资源漂移

Tests:
- `test:0acdc48dd7a68389b4b58df1764b091895e11ecad388f9e77a27f3fc278e77a8`
- `test:8d3ddfbea36adc6062b9a1cf3cbce873e7240769b21e7a28b9854c96da7e2305`

Tags:
- `investigation-report`

Contract:
- 未选 owner 的引用资源须与 pending 的内容、文件模式和合并阶段匹配。

Proves:
- 真实 Git 中只选引用资源的报告，未选 owner 的资源工作区字节与 pending 不同；`all` 拒绝，Git index 和工作区资源字节保持。
- 调查资源选择单元接受同字节、同模式及 stage 0；分别拒绝内容不同、缺少 pending blob、模式不同与 stage 2。
