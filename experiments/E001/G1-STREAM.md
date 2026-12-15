# G1t · 逐字节 P1

基线 49d8986。假设七处专用转义调用均可替换为付费字节循环，保持 0x7d、异或 0x20 规则、字段布局、工具和预算不变。复跑 P2/42 → P1/24 的四组及等成本移除，共九段，发现 40960、迁移 16384 tick。要求三图无 ByteStuff 和 TLV 指令、重放一致、目标实际转义 ID 17，比较成功、发送数及费用。失败保留。下一轮交换前两个字段，检验能否从公开帧识别。

复跑先设 `$env:RUST_MIN_STACK='16777216'`，再执行 `cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary stream_transfer -- --nocapture`。一项九段通过，日志 local/g1t.log。P2 发现 C/D 均 32040 A。P1 迁移 C 36909 A / 3086 tick，D 35970 A / 2259 tick，移除 36938 A / 3086 tick。三者各 77 次发送，24 B，结果 1504606835。A、B 单次发送退出。相比 G1s，D 增加 15371 A，包含程序安装与执行。初始字节从 96548 增至 127893（不含导入）。删除专用指令不等于学会转义规则。
