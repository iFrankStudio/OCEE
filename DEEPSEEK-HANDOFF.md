# OCEE 研究交接 · DeepSeek Harness

交接日 2026-12-19。研究基线 `8c94958`（G1dk），本次只交接文档。请在现有本地 OCEE 仓库接手研究，先完成下述 G1dl，再依实测结果推进。用中文向用户报告。不要从远端重建工作树，交接前本地 main 比本地记录的 origin/main 领先 427 个提交。接手时重新核实分支、工作区、暂存区和最新提交。若此文与后续检查点冲突，以最新用户指示、仓库约定和实测证据为准。

## 研究问题和边界

OCEE 是独立于相邻 cioc 的开放式演化赛博生态研究。长期研究个体如何在资源受限的数字环境中形成工具、积累经验并持续适应。当前 E001 检验三个可分离的问题：能否依据公开反馈发现并正确使用模拟计算服务，能否形成可重复调用的工具，能否凭合法继承的经验在未见协议上获益。

这是本地确定性 Rust 模拟。个体只通过 VM 和世界动作接触模拟节点。不要接入真实网络、外部服务或主机文件，不把隐藏种子、服务内部状态、独立参考答案或审计结果泄漏给个体。独立服务副本用于事后核对。研究者植入的能力、题目和答案必须单列。不要把重放成功、通过开发测试、节费或返回成功等同于正确作答或开放式演化。

G0 已过，G1、G2 未过，尚未完成开发集校准和预注册。A 固定，B 随机无反馈选择，C 仅段内适应，D 跨段累积。四组共享预算与初始条件。近期 G1 实验用 C 组测试同一段内连续任务，B0/B1/B2 是任务序号，不能据此宣称 D 优于 C。A、B 的资源费用按节点分别报告。

## 接手阅读顺序

1. [仓库约定](AGENTS.md)、[检查点末尾](07-ENGINEERING-CHECKPOINT.md)、[G1 实验协议末尾](experiments/E001/G1-STREAM.md) 和 [路线图](09-RESEARCH-ROADMAP.md)。README 的历史摘要不代表最新进度。
2. [世界](01-WORLD-SPEC.md)、[个体](02-ORGANISM-SPEC.md)、[实验协议](03-E001-PROTOCOL.md)、[工程契约](04-ENGINEERING-CONTRACTS.md)、[初始能力](05-INITIAL-ORGANISMS.md)、[实现与验收 §9](06-E001-IMPLEMENTATION.md)、[设计决策](08-DESIGN-DECISIONS.md)。
3. [代码布局](CODE-LAYOUT.md) 与 [CI 预算](CI-REPLAY-POLICY.md)。crates 下 world-kernel 管 tick、消息、权限、资源与快照，organism-vm 执行程序图，protocol-sim 实现模拟协议，organism-seeds 提供候选和实验，calibration-solver 提供独立校准参照。
4. 本轮从 [checkpoint.rs](crates/organism-seeds/tests/g1_boundary/progress/checkpoint.rs) 的 known_answer、history_screen_graph、audit_changed_reply、received_query 和 check_cold_publication 进入。看 [turnover.rs](crates/organism-seeds/tests/g1_boundary/turnover.rs) 的 sequence、input、audit_frames，[metered.rs](crates/organism-seeds/tests/g1_boundary/progress/metered.rs) 的 search_epoch 以及 [pressure.rs](crates/organism-seeds/tests/g1_boundary/pressure.rs) 的 reset_execution。优先复用现有实验夹具，新增独立研究可拆主题文件。

## 已验证的事实

- G1dg–dh 已出现历史高字节误拒与误收，顺序搜索能重新接受曾拒绝的值。G1di 临时改码下等长误收，早期 17 停滞仍未解释。
- G1dj 在 208700、207090 两种子上，B2 全段固定协议，16 返回 SUM32 时误发 1588851417，短 HELLO 对照继续到 18 得到 FOLD32 真值 1504606851。B1 到 B2 仍有一次切换。
- G1dk 在 208700 上，研究者给出 B1 输入 [0,1,0,0] 和答案 2。History 发布 1，3185 A。KnownAnswer 拒绝 1 后发布 2，5746 A，短回复对照 5645 A。后两支 B2 复用 18 正确，3065 A。各段各付 24 B。只验证到 B2，当前按请求 ID 低位选择校验任务，不能直接外推 B3。

## 首项任务 G1dl · 同值校验是否留下可复用的错误经验

交接时尚未运行。先在 G1-STREAM.md 写明假设、基线、对照、预算、变量和判据，再做实验。以下是待验证预测。

- 沿用 G1dk 的 208700、KnownAnswer、B0 引导、B1 前固定的 16 HELLO/SUM32 和 18 RESULT，1440 A、每 64 tick 重置执行态、每任务至多十期。同一程序和预置答案 2。基线题 [0,1,0,0] 区分 SUM32=1 和 FOLD32=2。新题 [2,0,0,0] 两者都得 2。只换 B1 题目。保留原三支和失败历史。
- B1 验证实际提交的四个操作数、实收 16、两种计算独立同值、发布 2、版本、成功返回和持久化的结果操作码。旧 audit_changed_reply 对错误和要求 sum != truth，不能删掉原断言。为同值情形设明确的独立判据。用隔离副本核对 18，不能代替个体实际查询。
- 两支 B2 均用 B0 原题改末项 11，不能从已替换的 B1 构造。无 B2 答案注入。核对重启前后的持久记录以及实际使用路径。16 也是顺序搜索起点，只见发送 16 不能证明复用。结合状态读取、程序路径或配对干预，例如仅改变合法历史提示的对照，区分记忆驱动与从头搜索。证据不足时只报告重复选择。
- 若 B1 正确却记住 16，B2 因复用 16 未查 18 并成功持久化错误和，才支持完整假设。分别记录未触达、超时、纠正、误发与证据不足。检查逐期快照复演、发布版本、只读冷启、两节点账单与重复计费。比较实际 A 和期数。保留负结果，禁止为符合预测而放宽判据。

## 本地复跑与交付

从 OCEE 根目录执行 PowerShell。基线命令如下，新增用例若另命名，请另跑对应过滤器并确认命中。Windows 上等待前一测试程序退出再重新链接。

~~~powershell
git status -sb
git diff --cached --stat
git log -3 --oneline
$env:RUST_MIN_STACK='16777216'
cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- known_answer --nocapture
cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- history_screen --nocapture --test-threads=2
~~~

按影响做定向检查，集成节点再做全量验证。日志与快照仅放 experiments/E001/local/，编译缓存用 target/。不要提交凭据、缓存或原始日志。保留用户已有改动。完成一轮后更新实验协议与 07 检查点，注明日期、基线、命令、样本、结果、局限及下一步。核对 git diff --cached 与 git diff --cached --check 后仅本地提交相关文件，英文动词标题含 E001 和实验号。复查 git log -1 与 git status --short。向用户报告短哈希、验证范围及风险。未经明确授权不推送、不建 PR、不触发远端工作流、不重写历史。

## 后续里程碑

根据证据选择最小后续实验。若同值题导致误选，可比较增加一道可区分题的收益和成本，再逐步减少宿主先验。优先补足 G1 的四组隔离、原生行为、工具移除反事实和未见协议证据。B39f 暂停。G1 通过后才进入至少 8 个开发种子的四组配对校准，随后评审 G2、冻结并预注册，正式样本按功效确定且至少 30 个配对种子。详细门槛以 03、06 和路线图为准。
