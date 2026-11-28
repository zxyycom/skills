### Case RESOURCE-EAGLE-MEMBER-FILENAME-001: 成员文件名命中确切引用

Tests:
- `test:2083ff7bb0181ba19adfbb8123814aa425bbc5b3d875243104d5e8f08c7a0fe1`

Tags:
- `resource-records`

Contract:
- 同版主文件和独立的具名成员各自可由原文件名找到，不按相同内容摘要丢失成员命中。

Proves:
- 两份同摘要、不同 Eagle 原件位置的真实合成文件分别登记；各自独立 basename 只命中正确版本或成员引用，依据为 filename。
