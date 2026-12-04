### Case NATIVE-RECORD-TXN-ATOMIC-001: 独占新建遇已有文件时不覆盖

Tests:
- `test:9dd867f462b16b35ff8860b3daeae31d2573e26a589663ca81dac22cbc0382ee`

Tags:
- `record-rust`

Contract:
- 实际目的文件先于新建事务出现时，事务应失败且不得覆盖。

Proves:
- 使用要求文件尚不存在的真实事务写入一个已经存在的文件，结果为错误、未改且未提交，原字节不变。
