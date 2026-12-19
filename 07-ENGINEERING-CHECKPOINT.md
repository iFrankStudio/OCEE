# OCEE-0 工程检查点：P1/P2/P3 初始实现

- **日期**：2026-11-19
- **状态**：工程原型可运行，**E001 尚未校准、未预注册、未产生科学实验结果**
- **最近已确认全量 CI**：[GitHub Actions #44519428660](https://github.com/iFrankStudio/OCEE/actions/runs/44519428660) — Rust workspace **113 passed / 0 failed**（S24 最新成功基线）；[S25 定向 #44524418058](https://github.com/iFrankStudio/OCEE/actions/runs/44524418058) **1 passed / 0 failed**；S25 全量 [#44524418089](https://github.com/iFrankStudio/OCEE/actions/runs/44524418089) 待最终验收。
- **适用基线**：[04 工程契约](./04-ENGINEERING-CONTRACTS.md)、[05 个体基线](./05-INITIAL-ORGANISMS.md)、[06 实验实现](./06-E001-IMPLEMENTATION.md)

## 已实现并由 CI 验证的能力

### P1 — 世界内核（初始可运行切片）

- 逻辑 tick、环境事件先行、epoch 授予、受限资源账户、延迟消息队列、A→C 可达、A→B 直连禁止。
- 世界快照与还原、稳定有序状态、SHA-256 状态摘要和事件审计链。
- 带版本的本地对象、CAS 与存储配额原子拒绝。
- **未实现** SQLite 事务持久化、完整权限与跨内核版本规范序列化；当前 JSON 快照主要用于实验原型。

### P2 — 可修改个体 VM（初始可运行切片）

- 类型化程序图、字节计算、算术与 SHA-256、规范程序哈希、静态验证和 gas 限额。
- 有界 `RepeatBounded` 循环（每个头最大 256 次）、循环计数在 continuation 中持久化；任意无界 CFG 环仍被禁止。
- 活动程序发出单项世界操作意图，反馈在后续 tick 恢复执行。
- 不可变候选程序写入、CAS 切换活动版本、历史版本回退；隔离 `EXEC` 支持纯计算和**已授权本地快照只读**，禁止外部写入和消息探测。
- 目前原型 `EXEC` 世界动作能够接受受限输入字节；S1/S3 在 VM 内通过内容寻址程序版本，生成并自行采用一个固定算法模板衍生出的工具。该工具的结构来自人工先验，不能算真正的新算法发明。
- **未实现** 跨函数 `CALL`、完整 `Unit/Result<T>` 类型、开放式图组合搜索；当前已有通用单节点 `RewriteOp` 和有限候选选择示例，但这些搜索策略来自研究者初始程序。自修改端到端测试所用候选由研究者事先构造，**不是自主涌现**。

### P3 — 模拟异构协议与远程服务（初始可运行切片）

- `ocee-protocol-sim`：P0（marker/length/XOR）、P1（escaped delimiter/XOR）、P2（嵌套 TLV）的种子确定性编码、解析与错误处理。
- C 节点接收请求并调用 B 的唯一有界运算 `FOLD32`，B gas 实际扣除；`REMOTE_EVAL` 和 `RESULT` 按请求编号关联，具有幂等性与异步可见语义。
- C→A 反馈通过定时消息返回，并扣除通信预算；不使用真实网络或宿主命令。
- 每 256 个逻辑 tick 在 `/public/C/hello` 发布一对合法 HELLO 帧，供个体通过世界 `READ` 观察；不可通过 READ 获得私有协议生成参数。
- 隐藏协议参数目前存于世界权威状态。协议实验夹具以研究者视角构造合法请求用于验证服务，**还不是个体自学协议**。
- 新增有限公共反馈探测研究夹具：给定 HELLO 样例、已知 P0/P1 通用分帧规则和可见错误码，能够在有限请求内发现 REMOTE_EVAL opcode；这**不是**从零推断所有协议规则，也不覆盖 P2，不能作为真实 S 型学习结果。
- 已有开发用固定 3 个 u32 的可见 FOLD32 工作项，存储于 `/public/E001/job0`。S2 通过读取该工作项构造 P0 请求并实际调用 B，随后用有限探测发现 RESULT 操作码，收到并保存远程结果；见 [S2 开发记录](./experiments/E001/DEV-S2.md)。这不是正式工作项发布与评分系统。
- **未实现** E001 正式任务调度与评价与统计、服务版本变化事件、真实 S/O 初始程序、独立受限参考求解器、真实可学性校准。

### S0/S1 — 个体行为起步（开发集证据，非 E001 正式结论）

- S0 是由研究者注入的最小 VM 程序，通过 `/public/C/hello` 观察、发送公开合法 HELLO 样例、轮询反馈并自主保存到 `/self/observations/*`。P0/P1/P2 × 两个种子均在 CI 中通过。
- S1 是更具针对性的**P0 已知 XOR 分帧先验**程序。它不知道隐藏 opcode，逐一构造候选、依据 `BadBody` 错误反馈选择并保存 `/self/discoveries/p0-operation-candidate`；两个开发种子下通过。
- 控制组关闭诊断选择机制，同样尝试 112 个候选但不保存发现。该对照是研发机制消融，**不替代** E001 的 A/B/C/D 实验组。
- S1 使用 `100000 A gas/epoch` 的开发额度，而不是正式 E001 资源配置；不能把这两次成功视为在预定稀缺资源下已成立。
- S0/S1 都不生成新可执行程序，也不证明未知 P1/P2 完整语法推断、远程任务成功或跨 episode 能力迁移。详见 [开发实验检查点](./experiments/E001/DEV-S0-S1.md)。

### S2 — 已知家族内从发现到远程计算结果（开发集）

- S2 利用 S1 保存的 P0 REMOTE_EVAL 候选，结合世界公开的工作项生成正确 FOLD32 请求；B 消耗 20 gas（3 个 u32 的开发任务）。
- 个体使用已赋予的 P0 帧格式知识，通过错误反馈与响应长度/校验信息发现 RESULT 操作码，读取并保存 `/self/results/job0/value_le`；两种开发种子的结果由独立算式交叉验证。
- S1→S2 的程序切换由研究者执行，不是个体自创程序；尚未证明累积演化、自主创造工具或跨协议家族迁移。

### S3 — VM 内生成可执行工具（开发集，模板特化）

- [研究事实记录](./experiments/E001/DEV-S3-SPECIALIZATION.md)：S1 的扩展个体无需人工阶段切换，自行生成并试运行工具版本、注册工具、使用它构造公开工作项请求，并收到 C/B 回执。
- P0 三个开发 seed（7、42、99）通过；同一生成工具可处理 1/4 u32 两种不同长度的测试工作负载，B 计费分别 12/24 gas；无诊断反馈时工具不能生成。
- 生成程序的帧构造结构仍然由研究者作为模板片段提供；**不计为新算法、新能力语义或 M0 达成**。

### S4 — 结构性修复的最小可检验证据

- VM 新增通用 `RewriteOp`：能基于规范化程序 JSON 修改任意指令节点，重新验证类型和控制流，正常计费；不会自动选择任务策略。
- [S4 开发记录](./experiments/E001/DEV-S4-STRUCTURAL-REPAIR.md)：错误的 Len checksum 候选能合法执行，但功能验证失败，个体才在有界循环内改为 XorFold 后注册并实际调用 B；开发种子 7、42 通过。
- 关闭结构改写的消融无工具产生；另有 S3 错误校验和负对照确保 `EXEC Ok` 不被误判为工具功能成功。
- **P0 专用假说、操作符集合、比较规则仍为初始先验**；这是一次有界一节点结构修复，不是开放式程序合成，也不是 M0 达成。

### S4 标准资源预算下的可行性诊断（仅开发集）

- [详细数据](./experiments/E001/DEV-S4-RESOURCE-CALIBRATION.md)：种子 7、42、99、2026，在标准 A gas 每 epoch 12,000 和开发 A gas 100,000 两种配置中均完成了 S4 工具生成与 B 任务；均保留失败计数。
- 标准配额下完成 tick 介于 246～1,237；3 个种子遭遇 666～673 次 gas 拒绝。开发配额下为 246～571 ticks，均无 gas 拒绝。标准实验中的资源停滞主要来自外部 epoch 刷新，不等同个体学会主动资源调度。
- 初始程序安装成本也占用第一个 epoch 配额，但没有计入自主 tick 的 VM/世界费用统计；经济性评估必须计入完整生命周期。
- 这些种子全部是开发种子，不能用于 G2 正式集或推断总体成功率。

### S5 — 数据样例指导的封闭词表结构搜索（辅助研究）

- [S5 开发实验记录](./experiments/E001/DEV-S5-OPERATOR-SEARCH.md)：世界公开两组标注输入输出以及一个无标签保留输入，隐藏参考算子留在世界/研究端。
- 一个不随规则切换的 VM 搜索个体，在 `Len/XorFold/ByteAt` 词表内生成多个类型化可执行候选，用 `EXEC` 与训练样例反馈选择、注册并在保留输入上执行；六个开发种子覆盖三种目标算子，均通过。
- 对照组只有首个候选：遇到 `Len` 成功，其余两种规则失败。所有测试使用原定每 epoch 12,000 A gas。
- **词表、骨架、试验次数与样例比较器全部预置；该辅助任务未调用 C/B，也不属于 E001 的协议跨家族适应证据。**

### S6 — 固定语法中的多节点组合（辅助研究）

- [S6 研究记录](./experiments/E001/DEV-S6-COMPOSITION.md)：复用 S5 的 VM 内监督式样例选择路径，将候选从单节点扩大为两个一元节点与一个二元组合节点（18 种候选）。
- 全部 18 个隐藏规则配置（其中存在语义等价类）通过非空保留输入核验；固定第二个一元节点为零的机制消融无法解决需要两种输入特征的组合任务。
- 新增 `Div(U32,U32)` 用于通用候选索引分解；世界单独发布 /public/E001/compose 的两个标注样例和无答案保留输入。仍不依赖 C/B 服务。
- **组合节点与候选集合是研究者事先提供的有限语法**，并非新原语创造、策略自发成长或 E001 G1/M0 通过；S6 主实验最初使用 100,000 A gas/epoch，后续三种子标准预算校准已完成，但不是正式 G1 校准。

### S6 标准配额校准与边界反例

- [研究记录](./experiments/E001/DEV-S6-COMPOSITION.md)：三组公开开发种子（0、7、16）在每 epoch 12,000 与 100,000 A gas 配置下均完成，tick 8 / 18 / 36，全部无 gas 拒绝。原定配额尚未成为本次小型组合搜索的瓶颈。
- 全部 18 种隐藏组合配置的成功工具又各经独立四组非空未见输入验证；但空输入违反部分生成工具的隐含前置条件，触发 `VmError::Range`，虽参考函数对空输入存在定义。已以负面测试封存，不得宣称全类型域泛化。
- `EXEC` 动作次数包含候选试验、第二样例验证和保留输入，不可直接作为候选数量报告；[S6 资源报告](./crates/organism-seeds/examples/s6_calibration.rs)已按真实计数语义更名，较重校准转为[按需运行](./.github/workflows/s6-calibration.yml)。

### S7 — 已采用工具故障后的受限控制流修复（辅助研究）

- [S7 研究记录](./experiments/E001/DEV-S7-BOUNDARY-REPAIR.md)：同一活动 VM 在完成 S6 有限搜索/注册后自主测试空字节输入；三个开发 seed（2、5、16）观察到实际隔离 `InvalidCode`，记录故障，并用通用图插入在已注册工具前添加空输入分支，独立验证和 CAS 采用。
- 新旧程序版本均保留、活动初始程序未由研究者切换；错误补丁返回 1 的对照即使程序可执行仍被拒绝，禁止修复的对照保留故障状态，无故障 seed 0 不发生多余修改。
- VM `PrependBlocks` 操作重验证全部图与类型，保持无界 CFG 环拒绝和 gas 计量；相关安全不变量已有最小测试。
- S7 的正确零值假说、守卫块结构和空输入探测策略仍为人工预置；后续 seed 2 在原定 12,000 gas/epoch 下通过针对性测试，但仍未完成分阶段 gas 统计、跨 episode、P1/P2 及正式对照校准。

### S8 — 故障后有限修复候选选择（辅助研究）

- [S8 证据](./experiments/E001/DEV-S8-REPAIR-SEARCH.md)：首次候选程序合法可执行、但空输入返回 1；个体从环境观察到实际输出不符合预置目标 0 后拒绝，再在同一 VM 的受限 RepeatBounded 内生成第二版，执行回归测试并 CAS 采用。
- 三种开发 seed（2、5、16）在原定每 epoch 12,000 A gas 配额下通过；禁止第二次尝试时无法修复；无故障 seed 0 不发生无谓修改；S7 seed 2 在标准配额下也通过。
- **返值词表 [1,0]、正确值 0、控制流守卫与搜索顺序都被研究者预置**。这是有限候选范围的反馈选择，不是正确修复算法的自主发现。完整资源成本、跨 episode 和正式 E001 仍未验证。

### S8 标准资源预算全生命周期计量（开发集）

- [CI #44228823269](https://github.com/iFrankStudio/OCEE/actions/runs/44228823269)：**47 passed / 0 failed**；[资源计量代码](./crates/organism-seeds/examples/s8_cost.rs) 覆盖 S8 seed 2/5/16、S7 seed 2、S8 单候选失败和无故障对照。
- 三个 S8 成功 seed 的安装至终止总 tick **24/30/48**，累计 VM+世界动作 gas **3,597/4,671/7,865**，存储 **20,530/21,533/24,512 字节**；全部 **0 gas 拒绝**，存储上限 262,144 字节。
- 同 seed 2 的 S7→S8 多候选试验额外成本：**+684 gas、+1,942 字节、+2 tick**。此为具体实现比较，不是统计推断；未衡量跨 episode 复用收益和正式任务价值。
- 详细原始数据、口径与局限见 [S8 研究记录](./experiments/E001/DEV-S8-REPAIR-SEARCH.md)。

### S9 — 环境边界见证指导修复与证据不足时拒绝采用（开发集）

- [S9 研究记录](./experiments/E001/DEV-S9-BOUNDARY-WITNESS.md)；[CI #44236131831](https://github.com/iFrankStudio/OCEE/actions/runs/44236131831) **成功：49 项 workspace 测试通过，S8 计量和 manifest 通过**。
- 原工具实际空输入 `EXEC InvalidCode` 后，世界才发布模拟的外部边界见证。相同 VM 初始程序在两次一致证据为 0 或 1 时生成、验证并采用相应守卫补丁；证据缺失、相互矛盾或关闭见证读取时保留旧工具，保存未解决状态。
- 采用标准 12,000 A gas/epoch 和 256 KiB 存储；测试涵盖 seed 2、5、20、23、38、41 及 seed 5 的无见证消融，快照重放与非空回归核验。
- **能力来源限制**：见证的目标由研究者控制的世界模拟提供，正确性不由个体独立发现；候选集合 [1,0]、守卫语法和选择策略仍预置。两个一致观测不代表可信。此结果仅支持有限外部监督下的条件修复/拒绝决策，**不证明新算法发明、开放式演化或 E001 M0**。

### S9 — 故障后模拟外部见证与不确定性处理（开发集）

- [S9 研究记录](./experiments/E001/DEV-S9-BOUNDARY-WITNESS.md)：初始 VM 不再包含正确目标为 0 的比较器。世界仅在已注册工具真实空输入执行失败后发布公共边界见证，两份同值观察引导修复；无证据、冲突或禁用见证则明确保持未解决、不 CAS 更新工具。
- 在开发 seed 2/5/20/23/38/41 下覆盖目标 0/1、缺失和冲突；原定 12,000 gas/epoch 下正常完成。CI #44253475161 **58 passed / 0 failed**，并打印 S9 初始程序哈希。
- **重要负面结果**：seed 17 的初始工具对空输入正常执行却返回与参考规则不符的数值；由于没有执行错误，故障触发的外部证据不会发布，S9 未发现静默语义错误。不能把“不会抛异常”解释为“输出正确”。
- 两份观察均出自研究者定义的同一模拟世界函数，**不是独立、可认证的真实证据**；完整程序骨架和两候选列表仍是人工先验，不支持独立算法发明、正式 E001 或 G1/G2 达成。

### S10 — 在未报错时主动检验语义正确性（辅助研究）

- [S10 开发实验](./experiments/E001/DEV-S10-SEMANTIC-PROBE.md)：同一初始 VM 在 seed 17 遇到 `Ok(0)` 的**静默错误**（参考为 1），主动读取已执行工具的模拟边界见证、隔离复查、记录实际返回值，再生成及 CAS 采用正确修复；这突破了 S9 只在运行故障后才取证的限制。
- seed 2/5 运行故障仍可修复；seed 0 已正确则不变；seed 20/23 无效或冲突证据不采用；禁止语义反馈时 seed 17 继续保持错误结果。按原定 12,000 A gas/epoch 测试通过。
- S10 世界报告现在要求关联**真正执行**（Ok 或 InvalidCode）的注册工具调用；gas 被拒绝时不产生报告。CI #44253475161 **58 passed / 0 failed**，含专门安全回归。
- **测试输入空串、世界的语义正确性标签、两个同源见证、两类补丁及候选结构全部预置**。此能力不代表开放式自主语义发现、不意味着能识别伪造的见证；G1/G2 仍 NO-GO。

### S11 — 双模拟证据通道交叉核验（辅助研究）

- [S11 研究记录](./experiments/E001/DEV-S11-CORROBORATION.md)：世界在真实的注册工具 `EXEC` 后分别发布已有的模拟见证与独立代码实现的第二核验值；活动个体对第二来源做任务/输入范围、标签数量和值匹配检查，只有一致才进行原工具比较、候选修复和 CAS。
- seed 2/5/17 的正确模拟来源支持修复，seed 0 无需修改，缺失或冲突不采用。关闭第二来源也不采用；**污染单一来源**会被拒绝，**同时污染两来源**仍使个体采用语义错误的版本，作为明确负面结果保留。
- [CI #44253475161](https://github.com/iFrankStudio/OCEE/actions/runs/44253475161) **58 passed / 0 failed**。原有资源拒绝安全断言已扩展至第二通道，并在 #44253475161 通过：未实际执行时不得泄露隐藏答案。
- 两个参考函数是**同一模拟世界及 seed 控制的代码实现**，而非真正独立且认证过的现实来源。测试输入、候选集合、比较与采用策略均为人工先验；无来源身份协议、可信度推断、跨 episode 或未知 P1/P2 学习证据。

### S12 — 模拟证据的来源声明与程序版本绑定（已通过 CI）

- [S12 开发记录](./experiments/E001/DEV-S12-PROVENANCE.md)：为两条模拟证据增加来源声明及受检程序哈希，并让活动 VM 在使用证据前验证；添加来源污染、跨版本替换、机制消融与双来源共同伪造的聚焦测试。
- [最终 CI #44257611715](https://github.com/iFrankStudio/OCEE/actions/runs/44257611715) **60 passed / 0 failed**；跨程序替换对照使用了**实际保存在版本库内的另一份合法程序哈希**，而非仅仅一个格式错误的字符串。
- 正常种子仍能完成修复和拒绝；源角色标识或受检哈希不符时拒绝 CAS，移除验证机制后不符哈希依旧可能被误用。两个通道同时伪造元数据与数值依然无法保证真实性；同版本重放也未校验。
- **元数据声明并非来源签名；所有额外判断和有限修复语法仍由研究者赋予。**这是程序上下文绑定，不是可信认证或 E001 M0。

### S13-A — 个体生成的探针挑战（并行开发路线）

- [S13-A 研究记录](./experiments/E001/DEV-S13-CHALLENGE.md)：个体从受限 `OBSERVE` 反馈生成并保存探针挑战，在自己发起 `EXEC` 后逐项核对两个世界报告的挑战回显；真实旧运行中相同程序/输入的报告无法通过本次不同挑战核验。关闭挑战检查则会接受重放。
- [同一最终 CI #44264595858](https://github.com/iFrankStudio/OCEE/actions/runs/44264595858) 的工作空间 66 项测试包含此路线的正常/重放/消融/共同伪造对照。其初始哈希与下述 S13-B **不同**；不能把两者拼成一个已验证的个体。
- 挑战来自公开世界可观察状态，**不具备密码学不可预测性**；同时伪造两份报告仍可导致错误采用。探针输入、挑战生成和校验规则均是研究者先验。

### S13 — 精确 EXEC 反馈绑定与同版本重放（辅助研究）

- [S13 研究记录](./experiments/E001/DEV-S13-EXEC-RECEIPT.md)：世界对实际 `EXEC` 输出增加可选的 `exec_step`（仅 Ok/InvalidCode，不包括 gas 拒绝）；个体自行保存那次工具执行反馈，然后将两条模拟报告的 `observed_after_step` 与该执行序号比较，失败则记录 `replayed_execution` 且不采用。
- 开发 seed 5/17 的严格重放控制：**同一已注册程序、相同空输入、第一次真实 EXEC 生成合法旧报告，然后个体第二次真实 EXEC**；S13 拒绝旧报告，S12 机制消融却接受，隔离了新鲜度绑定的因果作用。
- 正常修复与无效监督的保守拒绝依旧成立；两个模拟报告若由特权测试夹具同时改写成**本次执行编号下的一致假值**仍会诱导错误采用，是必须保留的负面结果。
- [最终 CI #44264595858](https://github.com/iFrankStudio/OCEE/actions/runs/44264595858) **66 passed / 0 failed**。当前逻辑步回执只在 u32 有效范围发行，报告没有签名；所有挑战策略和修复候选仍由研究者预置，**不能推断独立来源认证或 E001 M0**。

### S14 — 跨 episode 自建工具继承、验证与重新学习（开发集）

- [S14 工程记录](./experiments/E001/DEV-S14-EPISODE-TRANSFER.md)；[已通过 CI #44266619063](https://github.com/iFrankStudio/OCEE/actions/runs/44266619063)，**68 passed / 0 failed**。
- episode 1 的活动 S14 VM 在 S6 封闭词表内自行生成并注册可运行工具。下一 episode 是全新世界/协议实例与资源账户，研究者的 episode 驱动器通过普通受计费 `WRITE` 只搬运已注册的不可变程序和工具指针，不搬运 continuation、结果、邮件、权限或隐藏世界种子。
- 两个 episode 语义一致但世界 seed 不同（17→35，均 `seed%18=17`）时，同一初始 VM 在新世界验证两个有标签的公开示例后直接复用旧工具；与新世界从零开始的同程序对照相比，计入新世界初始安装和导入后的 gas **1,144 vs 4,691**、tick **9 vs 30**，导入成本 29 gas；新世界末存储 **14,499 vs 17,607 字节**。
- 不同语义（0→17）时，活动 VM 识别已有工具与新公开样例不相容，重新执行受限 S6 搜索，注册新工具并使用 CAS(0) 替换旧工具指针；成本 **4,884 vs 4,691 gas**、**34 vs 30 tick**，显式记录负迁移而非只挑选胜例。旧程序仍保留，不等于世界宿主救援。
- **严格边界**：迁移驱动器是研究者编写的；并非 VM 自己决定 world reset；迁移内容仅限两类明确对象，两个公开样例可能无法排除过拟合，所有表达式与回退策略仍为 seeded。既没有跨 P1/P2 未见协议家族，也不是 E001 A/B/C/D 完整实验或 M0。


- **S14 三 episode 追加 CI 复核（2026-11-18）**：[提交 b981a09b](https://github.com/iFrankStudio/OCEE/commit/b981a09b464a52676b96b5b8e3b7ed97e1fc892d) 对应 [Actions #44274013758](https://github.com/iFrankStudio/OCEE/actions/runs/44274013758) 已完成成功；S14 三项测试通过。17→35→53 同规则链，**包含首轮学习的累计 gas 为继承 6,979 / 全冷启动 14,073**，两次导入各 29 gas；约节省 50.4%。详见 [S14 记录](./experiments/E001/DEV-S14-EPISODE-TRANSFER.md)。此为开发集特选同语义路径，不抵消异规则负迁移，G1/G2 仍 NO-GO。

### S15 — 公开 HELLO 推断 P2 字段角色与操作码（研究端有限可学习性校准）

- [S15 详细记录](./experiments/E001/DEV-S15-P2-RESTRICTED-CALIBRATION.md)；[成功 CI #44298207558](https://github.com/iFrankStudio/OCEE/actions/runs/44298207558)：Rust workspace **73 passed / 0 failed**。
- 独立的 `ocee-calibration-solver` 库本身**没有生产依赖**；权威协议模拟器与世界内核只能在测试适配层作为 dev-dependencies 使用。参考求解器仅接收公开 HELLO 字节对和 `Frame` / `BadBody` / `Unauthorized` / `Other` 可见反馈，不能调用隐藏种子、生成器、服务内部对象、B gas 或外部参考答案。
- 12 个公开开发 seed，在 P2 基础 TLV/XOR 结构先验和有界 opcode 范围下，通过样例推断实例 tag 的角色和排列，经有限反馈查到 REMOTE_EVAL 与 RESULT，调用 B 的三元素 FOLD32 并正确取回数值。
- seed 7、42 的 world-level 测试从合法 `READ(/public/C/hello)` 开始，通过 A→C 的真实 `SEND` / 有延迟的 `RECEIVE` 调用，单 epoch 12,000 A gas 内完成；研究者在结束后审计 B 计费均为 20 gas、独立参考数值相等、世界快照回放一致。
- 负面样例（截断、marker 不符、错误 HELLO 配对）被拒绝。**未知 TLV 字节边界自身、诊断含义、三 u32 负载格式、以及诊断扫描策略均属于研究者先验**。这只是 G1 独立受限校准求解器的一个必要子能力，**不是活动 VM 自主推断协议、正式跨家族迁移或 M0 达成**。

### S16 — 屏蔽错误标签但保留合法帧：P2 可学性对照

- [S16 研究记录](./experiments/E001/DEV-S16-DIAGNOSTIC-FREE.md)；[已通过 CI #44304299358](https://github.com/iFrankStudio/OCEE/actions/runs/44304299358)，全部 76 项 workspace 测试通过。
- S15 的“诊断屏蔽”把**全部反馈**都替换为 `Other`（包括正确帧），只能表明那种扫描策略无法工作，**不能**推出诊断标签必要。S16 改为向 112 个候选 opcode 发送结构正确的三 u32 工作负载；在**所有错误标签均被掩蔽**时识别合法 status=0 接收回执，再用具有 u32 结果的合法响应找到 RESULT。
- 12 个 P2 开发 seed 均能远端求值，最多 151 次查询（设定上限 226），B 每次任务只计费 20 gas。真实世界 seed 7：S15→S16 查询 114→95、A gas 460→384、发送字节 **3,206→3,598**；seed 42：114→38、460→156、**3,206→1,232** 字节。两种策略有明显的种子敏感与流量/计算费用取舍。
- **结论边界**：S16 额外知道合法 FOLD32 请求体、ACK/RESULT 响应形状和 P2 TLV 语法；策略在研究端预置，非活动 VM 学习，更不说明任意陌生服务无需反馈即可学习。

### S17 — 不告知家族的有限三协议参考求解器

- [S17 记录](./experiments/E001/DEV-S17-THREE-FAMILY.md)；[成功 CI #44304851025](https://github.com/iFrankStudio/OCEE/actions/runs/44304851025)：**77 项工作空间测试通过**，含新增两项关键三协议参考测试。
- 同一个 `ocee-calibration-solver` 模块以**无家族标签**的公开 HELLO 请求/响应作为输入，检查 P0 LengthXor、P1 EscapedDelimiter、P2 NestedTlv 三种**研究者已声明**的语法假说；唯一匹配时还原此实例协议字段/校验信息，再以 S16 的“有效请求→合法 ACK→合法 RESULT”策略找到隐藏 opcode。
- 三家族×六个开发种子的协议级测试、三家族×两个开发 seed 的真实 A→C→B 消息测试均成功。参考求解器收到的只有帧或通用 `Other`，从不看到 `Family`、`Protocol`、实际 B gas 或隐含结果；测试结束后独立审计 FOLD32 值、B gas 20、A 单 epoch 12,000 gas 配额和世界快照一致性。
- 旧 `crates/protocol-sim/tests/restricted_probe.rs` 虽有受限探针注释，却通过特权 `b_gas_charged>0` 判断目标是否成功，不符合信息受限口径，已由更严格的独立参考模块及其测试替代。**P0/P1 的旧证据应以 S17 为准。**
- **严格限制**：没有第四种协议语法生成、没有新原语发明、没有活动 VM 自学、更没有跨 episode 迁移；初始三协议模板、有效 FOLD32 工作负载、响应辨别规则全部 researcher-seeded。仍不足以满足 G1/G2。

### S18 — P1 活动 VM 的完整远端 FOLD32 闭环

- [S18 研究记录](./experiments/E001/DEV-S18-ACTIVE-P1.md)及[CI #44313014356](https://github.com/iFrankStudio/OCEE/actions/runs/44313014356)：81 项 workspace 测试通过。
- 同一个研究者安装的初始活动 VM 完成 HELLO 观察、P1 样例推导 XOR 键、112 操作码上界试探、真实 C 交互、发现 REMOTE_EVAL、提交公开三元素 FOLD32 工作项、重新发现 RESULT、验证响应与持久化 u32；seed 7/42/99 结果均通过外部独立算式核验，B 仅计费 20 gas。
- VM 新增通用 `ByteStuffEncode/Decode` 和 `PackU16Be`，操作计入 VM gas。禁用 BadBody 选择时不调用 B；破坏 RESULT 帧识别时 B 仍完成计算，但个体不存结果、不能误报成功。
- **先验与结论限制**：P1 字节布局、转义、XOR、诊断选择、固定工作项构造、RESULT 形状和有界搜索策略均由研究者直接写入初始程序；未产生新程序版本，不能证明陌生语法发明、P2 活动 VM 学习、跨 episode 迁移或 E001 M0。G1/G2 保持 NO-GO。


- **S18 最终全生命周期计量**：[CI #44313014356](https://github.com/iFrankStudio/OCEE/actions/runs/44313014356) 81 项 workspace 全通过；seed 7/42/99 的实际 SEND 数为 177/23/125，世界 tick 2,270/124/1,331，VM gas **29,149/3,779/20,385**，A 总 gas **31,446/4,998/22,318**，B 各 20。默认 A 12,000 gas/epoch，seed 7/99 跨越多个 epoch。与 S17 宿主参考算法没有计入其 CPU 的 A 动作账本不能直接对比；详见 [S18 成本口径](./experiments/E001/DEV-S18-ACTIVE-P1.md)。

### S19 — 活动 P1 VM 生成可执行工具、跨世界继承候选

- [详细实验与先验审计](./experiments/E001/DEV-S19-ACTIVE-TOOL.md)；[S19 首轮 CI #44330835759](https://github.com/iFrankStudio/OCEE/actions/runs/44330835759) 成功，工作空间 **84 passed / 0 failed**。
- 活动 VM 从 P1 HELLO 和 BadBody 反馈中发现 checksum key 与 REMOTE_EVAL opcode 后，用两次受计费的 `RewriteOp` 特化预置编码器，计算不可变内容哈希，保存版本；只有 `EXEC` 输出匹配独立构造的预期报文，才写入工具指针并实际调用生成 B 工作项，最终 FOLD32 结果经过研究端公式审计。三 seed 7/42/99 均通过。
- 有效类型、`EXEC` 返回 Ok 但分隔符错误的反例会拒绝注册与远端执行，不能把“可运行”误判成“有用工具”。
- 跨世界 P1 工具继承、新世界真实 C 的 `BadBody` 探针验证、不兼容回退及 CAS(0) 替换，均由活动 VM 实施。[最终 CI #44335557937](https://github.com/iFrankStudio/OCEE/actions/runs/44335557937) **87 项 workspace 全通过**；在第二 episode 同一 S19 初始程序的比较中，兼容继承 **A gas 6,046 vs 冷启动 6,669**、tick 129 vs 130；不兼容继承回退 **A gas 7,070 vs 冷启动 6,669**、tick 139 vs 130；两组都包含 62 gas 的导入，所有实际 B 工作计费 20 且取得正确结果。对照新世界使用不同的 world seed 和公开工作项；兼容组 P1 protocol seed 保持不变，不是跨协议泛化。已验证 S19 在特化产生不可变工具版本而尚未注册之时进行快照恢复，终态与不间断执行一致，B 仅计费一次。
- **限制**：工具完整算法与特化结构被研究者预置；S19 是受限的代码特化和实用能力证据，不是陌生协议语法自动发现、原创算法或 E001 M0。G1/G2 NO-GO。

### S20 — 活动 P1 VM 双可执行工具的复用、局部回退和累计资源收益（已验证）

- [S20 完整工程研究报告](./experiments/E001/DEV-S20-DUAL-TOOL.md)，[最终 CI #44340938612](https://github.com/iFrankStudio/OCEE/actions/runs/44340938612) **93 项 workspace 全通过 / 0 失败**。与 S19 只有 REMOTE_EVAL 工具不同，活动 VM 经合法 C RESULT 响应发现隐藏 RESULT opcode 后，自己 `RewriteOp` 研究者预置编码模板，算哈希、写不可变程序、孤立 EXEC 校验并注册第二工具。
- 同一初始 S20 VM、全新 world seed128 / 相同 P1 protocol seed42 的对照：**冷启动 8,354 A gas / 136 tick**，仅继承 REMOTE_EVAL **7,731 / 135**（导入62 gas），两个工具都继承 **3,851 / 33**（导入124 gas）。双工具对冷启动节省 53.90% A gas，且每个成功世界 B 仅计费20。
- 失效旧经验的分离对照：两个不兼容工具继承时会实际验证并回退，A gas **9,144**、tick154，对冷启动增加790 gas；只有 RESULT 工具失效、REMOTE_EVAL 仍兼容时仅重新学习 RESULT、CAS(0) 替换其引用，A gas **8,120**，其它工具不受牵连。不能只选择正面节省结果。
- 三个 world seed 42→128→129 的新世界，**protocol seed 固定42**；跨 episode 只按受计费 WRITE 搬运两个不可变程序及引用，每轮不同公开工作项，所有 B 各计费20。首轮学习加两次继承累计 **16,056 A gas**，全冷启动 **25,064**，节省 **9,008 gas (35.94%)**，两次导入各124 gas均计入。
- 在生成的 RESULT 程序**已 WRITE 但 registry 尚未 WRITE**的状态快照重启，继续执行终态与未中断轨迹完全相等、B 未重复计费。
- **严守限制**：两份编码器的算法、P1 字节规则、修改点、任务形状、扫描/响应选择和成本优化策略均由研究者初始程序赋予，**仅证明同一 P1 实例的有限工具积累，不证明 P2/陌生语法、自发新原语或开放式演化**。S20 程序初始哈希由 CI manifest 输出，当前 **G0 GO，G1/G2 NO-GO**。

### S21 — P2 HELLO 字段推断与新请求实际使用（开发集）

- [S21 报告](./experiments/E001/DEV-S21-P2-TLV.md)，[CI #44355391031](https://github.com/iFrankStudio/OCEE/actions/runs/44355391031) **99 项工作空间全通过**。VM 增加四个通用 TLV 字节原语，均显式按字节成本计费；它们不内置 P2 私有 tag、物理顺序或 opcode。
- S21A 一个受限活动 VM 实际从公开 HELLO 的 request/response 对推断五角色 tag 与五字段物理顺序；六 P2 seed 7/42/99/272/335/1001 均匹配研究端事后独立验算。5 tick，A gas 3404–3406，B0；把 response 替换为同一 request 消融后不得伪造完整角色。
- S21B 初始活动程序使用自己的上述结果及公开 HELLO opcode 重新组装 request ID73、发送真实 C 并验证回帧；seed7/42/99/272 A gas4230/4231/4231/4231，各12 tick、SEND1、B0，研究端独立解码确认是真正的新合法 HELLO，不是公开样例重放。响应 body 判据故意错误时即使 C 已接受也拒绝保存。
- **研究限制**：五字段 TLV 的框架、固定 HELLO 行为、判别/验证规则及新通用 TLV 原语仍由研究者预置；S21A/B 是不同初始程序，既非 S20 P1 的跨家族迁移，也没有发明完整未知语法、发现 P2 私有 REMOTE_EVAL/RESULT 或完成 B 计算。G1/G2 NO-GO。

### S22 — 同一活动 P2 VM 的隐藏操作码搜索与 B 完整闭环（定向验证成功）

- [S22 完整记录](./experiments/E001/DEV-S22-P2-B-CYCLE.md)、[定向 CI #44440713315](https://github.com/iFrankStudio/OCEE/actions/runs/44440713315)：**3 项因果核心测试通过，0失败**；[全 workspace CI #44440432805](https://github.com/iFrankStudio/OCEE/actions/runs/44440432805) **104 项通过，0失败**，包括既有 S0–S21 核心回归。
- 首次在**同一个活动 VM**内串联 P2 公开 HELLO 字段 tag/order 推断、合法 frame 构建、112候选有界 REMOTE_EVAL 扫描、C 的 BadBody 诊断选择、从公开 job0 提交真实 B FOLD32 3*u32 任务、合法 ACK 校验、RESULT opcode 有界扫描及真实 u32 回收。私有协议参数和 B 账本仅供**研究端事后核验**，不是个体输入。
- seed7/42/99：世界 tick **2071/1047/1037**、A gas **25,076/12,953/12,599**、其中 VM gas **20,601/8,870/8,523**、SEND **96/40/39**、B gas均20。真实工作正文和返回值与独立 FOLD32 校验一致。
- 负对照：取消 BadBody 选择时 B0；错误 RESULT 预期长度时 B20但不保存假结果。注意它们仅约束研究者预置策略的因果证据。**完整 P2 TLV 五字段和 XOR、诊断及工作语义依然由研究者播种；不证明跨语法单个体演化或原创算法。**
- S21 的恶意内层 TLV 可能引发 InvalidCode 而非优雅故障，S22 尚未消除这一已确认缺口；不能把故障封闭误称为主动自愈。

### S23A — P2 可执行 REMOTE_EVAL 工具特化、验收及继承（定向验证通过）

- [S23A 实验与工程记录](./experiments/E001/DEV-S23-P2-EXECUTABLE-TRANSFER.md)、[三核心对照 CI #44455627472](https://github.com/iFrankStudio/OCEE/actions/runs/44455627472)：**3 passed / 0 failed**。完整 workspace CI [#44455627462](https://github.com/iFrankStudio/OCEE/actions/runs/44455627462) 的 `kernel` job 已结束为 **cancelled**，并非 success；因此 S23A 目前只有三项定向对照成功的 CI 证据，不能宣称该提交完整 workspace 回归通过。
- 同一个活动 VM 用 S21A 公开 HELLO 得到 P2 私有 role/order，再用 S22 的合法 C BadBody 得到 REMOTE_EVAL opcode，在 VM 内完成研究者预置的 TLV 编码器两处 RewriteOp、内容寻址、隔离 EXEC、C 功能性验收、CAS 注册。真实 B FOLD32 工作报文**必须由注册程序 EXEC 生成**，并由研究端独立验证返回值。
- 同 S23A 初始程序、target world128/protocol42：**冷 19,712 A gas/1132 tick**、兼容继承 **14,452/1057**（导入102、节省26.7%）、失效继承并 CAS 重学 **20,319/1142**（导入102、负迁移+3.1%），B 均20。seed99 的独立冷启动 19,277 gas/1127 tick 也通过。
- 先遇到128基本块和64KiB容量不足：没有保留任何放宽上限，改用研究者的五次有界角色识别共享图；共享反馈环由一次性 bounded 阶段约束。seed99 还暴露合法 RECEIVE=Empty 导致 InvalidCode，现由最多128次计费等待/重试处理，只有返回 Ok 才解析 payload。**不应将这些研究者故障排除误报成个体自行修复**。
- 先验 P2 格式、112候选、BadBody判据、FOLD32任务和完整可执行模板均由研究者预置；只证明已知格式下实例特化与迁移节约，RESULT 尚需冷搜索，P1→P2 同初始个体迁移尚无证据。G1/G2 NO-GO。

### S24 — 把异常 P2 回复转为可处理失败，并从真实 RESULT 补救任务

- [S24 完整实验记录](./experiments/E001/DEV-S24-RECOVERABLE-TLV.md)，[定向 CI #44502050065](https://github.com/iFrankStudio/OCEE/actions/runs/44502050065) **7项通过**。VM 加入研究者编写的通用总函数 `TlvMatchesOrder`，逐字节计费、输入 tag/order 为个体观察数据。S21B 回复路径在无保护 `TlvLookup/TlvReorder` 前检查，S22/S23 共用 ACK/RESULT 解析也以布尔判断拒绝不匹配内层字段。公开 C 回复额外合法内层 TLV 从过去的 `InvalidCode` 变为个体返回 `U32(0)`，不保存伪成功。
- S24B 是单独研究者设计的有界恢复程序：C 实际处理 B 工作且已扣费20，在 ACK 交付前被研究端注入额外 TLV；个体不承认损坏 ACK，改由合法 112候选 RESULT 探测取回独立 FOLD32 确认的答案。seed42：旧版1047tick、12,912 A gas；新版 [CI #44503380118](https://github.com/iFrankStudio/OCEE/actions/runs/44503380118) **1122tick、18,845 A gas（VM 14,663）、B20**，没有重复 B 工作。安全拒绝版本在同一注入后72tick返回失败、B也20。
- **限定**：修复与恢复策略均为研究者更新的初始程序和通用 VM 原语，不是活动个体的自我编程发现；外层无法解析的畸形 TLV、任意损坏字段、其它未观察故障仍不保证可恢复。S24 当前定向通过、全 workspace [#44502050056](https://github.com/iFrankStudio/OCEE/actions/runs/44502050056) 尚须核验。G1/G2 NO-GO。

## 已发现且修复的关键问题

- C/B 服务作业表初版使用 `BTreeMap<(actor, request_id), job>`，无法直接序列化为 JSON 对象键，导致世界快照计算失败；已改为稳定编码的字符串键，并通过世界快照重放验证。
- S2 首次结果查询使用了含计算负载的 REMOTE_EVAL 帧而不是 S1 的空负载模板，导致即便猜对 RESULT 操作码仍返回 `BadBody`；通过校正跨块传递的帧来源修复，重放测试通过。
- `EXEC` 的隔离读必须计入 gas；目前只允许本地授权观察与只读（含公开 HELLO 样例），禁止向 C/B 发送消息或修改对象。
- VM 循环可能跨多个 gas slice；循环计数必须属于可持久化 continuation，而不是非持久的宿主临时变量。

## G0/G1/G2 检查

| 闸门 | 状态 | 剩余必要工作 |
|---|---|---|
| G0 工程开工 | GO | 当前已在实施 |
| G1 允许开发/校准运行 | **NO-GO** | 具有非模板结构创新的初始 S 程序+冻结 hash、独立求解器更广泛协议/任务/预算校准、工作项/资源收益校准、必要持久化和权限审查、对照组实现 |
| G2 允许正式确认性 E001 | **NO-GO** | G1 通过后冻结 seed、统计功效/门槛及代码，预注册并确保开发/正式集隔离 |

**下一步推荐**：S14 已完成有限任务的迁移闭环；以 S18 活动 P1 完整闭环为基础，下一步在 S22 已通过真实 B 计算闭环的基础上，让 P2 实例级操作码与构造能力变为可复验/可继承的可执行工具，比较跨 episode 复用收益与负迁移成本，再检验一个初始程序的 P1/P2 跨家族选择、TLV 假说失效的优雅处理和更广独立校准，并构建正式 C/D 状态重置和对照；继续研究非模板结构创新，再推进正式工作项/统计和 A/B/C/D 四组对照。对完整 ISA、SQLite 与权限模型采用进入 G1 前的必要性审查，避免无关扩张。保持所有结论与来源证据可追溯。

以上是**工程验收记录，不是数字生命、智能或开放式演化的证据**。


### 2026-11-19 UTC — S23A 全量 CI 超时诊断与恢复待验

- [原始全量运行 #44455627462](https://github.com/iFrankStudio/OCEE/actions/runs/44455627462) 的 `kernel` job 第一次为 cancelled；定向重跑（attempt 2）在 **2026-11-19 07:12:37–07:32:53 UTC** 再次 cancelled，耗时约20分钟，恰好触及 `.github/workflows/rust-kernel.yml` 原有 `timeout-minutes: 20`。不能把取消当成测试通过或 Rust 断言失败；也不能排除有测试卡住，须看后续完整日志与运行结果。
- [工作流调整 ad4e515](https://github.com/iFrankStudio/OCEE/commit/ad4e515fc1b7abf7db4c7ff2acd57f0f308bfe6d) 将全量 job 的有限超时由20提升到35分钟，保留相同 `cargo test --workspace -- --show-output`、S8成本与manifest命令，不增加测试、不放宽个体 gas/存储/VM 上限。此变更触发新的工作流；**尚未取得该提交的完成 CI**。若35分钟仍未通过，必须定位慢测/挂起并优化，而非继续盲目延长。
- [S23定向 #44455627472](https://github.com/iFrankStudio/OCEE/actions/runs/44455627472) 三项通过仍有效，但不代替完整回归。S21内层TLV `InvalidCode` 未解决；这次是研究者 CI 设施维护，不是个体自愈。G1/G2仍 NO-GO。


### 2026-11-19 UTC — S23A 全量回归恢复：35 分钟上限内成功

- [工作流运行 #44485672595](https://github.com/iFrankStudio/OCEE/actions/runs/44485672595) 对应代码/工作流提交 [`ad4e515`](https://github.com/iFrankStudio/OCEE/commit/ad4e515fc1b7abf7db4c7ff2acd57f0f308bfe6d)，GitHub Actions 已报告 `completed / success`。`kernel` job 的 workspace 测试、S8 生命周期成本报告和开发个体 manifest 三个步骤均为 `success`；此前两次 20 分钟取消已由这次完整通过取代为最新全量回归证据。运行于 2026-11-19 08:12–08:37 UTC 完成，未触及 35 分钟上限。
- 本次通过仅证明当前工作空间测试和附加命令在该 CI 环境下完成；不证明测试外所有协议输入安全，也不证明 S21 内层 TLV `InvalidCode` 已修复。S23A 工具继承仍属人工预置生成/验证策略的有限开发集能力；未开始正式 E001，G1/G2 仍 **NO-GO**。
- 后续聚焦 S21 的异常内层 TLV 可恢复性：先将错误反馈与 VM 终止区分，再在同一活动个体内测试受限通用图编辑、独立自测、CAS 采用与跨 episode 复用。不能把研究者实现的错误处理算作个体自主发现修复。避免为单一新增测试重复运行全量耗时 CI。

### 2026-11-19 — S24 共用 P2 回复路径回归诊断

- [S24 有界恢复研究记录](./experiments/E001/DEV-S24-RECOVERABLE-TLV.md)。S21 和真实 B ACK 注入的 focused [CI #44502050065](https://github.com/iFrankStudio/OCEE/actions/runs/44502050065) 7项通过。
- [S22 定向 #44501847870](https://github.com/iFrankStudio/OCEE/actions/runs/44501847870) **failure**：BadBody 屏蔽组 seed42 1028 tick 合法 `RECEIVE=Empty` 未处理而 `InvalidCode`。正常三 seed 及错误 RESULT 长度对照通过不能掩盖该失败。
- [6abfdfa](https://github.com/iFrankStudio/OCEE/commit/6abfdfaad6634b8be2abb9244c4e9fd339ab8854) 已把 S23 现有有界空接收处理搬到 S22 基类，并让 S23 复用已有等价逻辑，避免重复基本块。S22/S23/S24 后继定向及全 workspace CI 待成功结果，**G1/G2 仍 NO-GO**。


### 2026-11-19 S24 历史全量回归：seed99 正向失败（后继已复现并修复）

- 本次复核 GitHub Actions **S22 [#44503380110](https://github.com/iFrankStudio/OCEE/actions/runs/44503380110) failure** 与完整 workspace **[#44503380220](https://github.com/iFrankStudio/OCEE/actions/runs/44503380220) failure**，两者共同指向 `crates/organism-seeds/tests/s22_p2_remote.rs:54` 的 `active_vm_p2_learns_both_hidden_operations_and_executes_real_b_fold32`，**seed99 返回 `Some(U32(0))`，预期 `Some(U32(1))`**。seed7/42 的同一正向用例已成功，阴性组两项通过；这不是单纯超时/取消，也不能宣称 S24 整套全量通过。
- 同一修订的 **S23 [#44503380158](https://github.com/iFrankStudio/OCEE/actions/runs/44503380158) success** 与 **S24 [#44503380118](https://github.com/iFrankStudio/OCEE/actions/runs/44503380118) success** 不能替代失败的 S22/全量。S24B seed42 资源计量已经变为 1122 tick、A 18,845 gas、VM 14,663 gas、B 20；旧成本不可沿用。
- 代码复核：S22 `s22_guard_receive` 对 `Empty` 使用 `RepeatBounded(128)`，耗尽后直接 `failed`；但现有测试仅检查最终返回值，**未记录 seed99 终止时的具体分支、是否重试耗尽、最后反馈或 C 服务事件**。因此目前只能把 128 次等待预算、消息延迟与资源调度视为待验证假说，不能写成已确认根因。
- **下一执行检查点**：先在 S22 seed99 单独增加最小诊断（终态 continuation/最近 RECEIVE 状态/实际发送及服务事件；不读私有答案作为控制输入），重现失败并确定因果；若确认重试耗尽，优先修正有界等待的语义/预算而非无限循环或盲目扩大限额。随后只运行 S22 定向 CI，成功后再考虑全量 CI。保留确定性、配额、错误拒绝和负面组；此处属于研究者工程修复，不是个体自主修复。**G1/G2 NO-GO**。


### 2026-11-19 S24 后继核验：共享预算耗尽已复现，分阶段真实高延迟重试通过

- [完整审计](./experiments/E001/DEV-S24-RECOVERABLE-TLV.md) 第6节；[历史重放定向 #44517653790](https://github.com/iFrankStudio/OCEE/actions/runs/44517653790) **2项通过**，同一 seed99 旧的全生命周期共享128次 Empty 限额**确实耗尽**：终态 U32(0)，tick1284、A14,197、B20。
- [研究者修复提交 0e8458c](https://github.com/iFrankStudio/OCEE/commit/0e8458c288802eb919d281c39dff9508f8b2a1f5) 把 S22 的空接收细分为远端操作码扫描、真实 B ACK、RESULT 三个不同 RepeatBounded（各 cap256，保持原有 VM 上限、真实成本和持久计数）。新 seed99 在默认网络延迟下 U32(1)、A18,529、B20，但三计数均为0，不能仅凭此例证明真正经历了高负载 Empty。
- 增加模拟消息延迟并保留全部 P2 私有参数及任务语义不变：delay4 的真实 Empty 为 **6+2+70=78**、A20,309、tick1207、B20、任务仍完成；最初 [#44518525140](https://github.com/iFrankStudio/OCEE/actions/runs/44518525140) 因测试设定的超过128压力门槛而失败，不能叫作计算失败。delay6 的真实 Empty 为 **12+4+140=156**，且每段≤256、最终 U32(1)、tick1313、A22,087、B20，结果匹配独立 FOLD32；[定向 CI #44519428630](https://github.com/iFrankStudio/OCEE/actions/runs/44519428630) **3项通过**。
- [同代码的 S22 定向 #44516301596](https://github.com/iFrankStudio/OCEE/actions/runs/44516301596) **3通过**、[S23 #44516301537](https://github.com/iFrankStudio/OCEE/actions/runs/44516301537) **3通过**、[S24 ACK 损坏补救 #44516301516](https://github.com/iFrankStudio/OCEE/actions/runs/44516301516) **7通过**。新 S22 seed7/42/99 A 分别39564/18986/18529，B 各20；S24B 受损 ACK 补救 A18,952、tick1122、B20。以上为新程序计费，不得沿用旧哈希的 gas。
- **完整 workspace [#44519428660](https://github.com/iFrankStudio/OCEE/actions/runs/44519428660) 已通过113项**，可用作 S24 基线；S25 新增快照试验仍需以自己的全量 CI 核验。该修复由研究者显式重构 VM 初始程序图，未证明赛博个体主动产生容错策略，更没有跨家族语法或开放式演化。G1/G2 继续 NO-GO。

### 2026-11-19 S25 — 真实高延迟状态恢复的完整审计一致性

- [S25 研究记录](./experiments/E001/DEV-S25-MID-RECEIVE-RESTART.md)、[定向 CI #44524418058](https://github.com/iFrankStudio/OCEE/actions/runs/44524418058) **1项通过/0失败**。S24 原 P2 活动程序不变，world/protocol seed99、C delay6；在 step1225、A gas18,978、B gas20、三段实际 Empty=[12,4,113]（共129），尚未保存 RESULT 时，测试主持者真实 JSON snapshot/reload。
- 恢复后的 VM continuation 持有相同有界计数、pending transport、审计链和资源状态，两条世界继续执行均在 step1313、A gas22,087、B gas20、Empty=[12,4,140]（共156）完成真实 FOLD32。逐条 `World.audit` 完全相等、最终 state hash 相同 `c0f2dca98cbe5825bdd8678db7c07af3a4641e547f2a398b52c8d6de4af02977`。不是只做完成后的快照 round-trip。
- S25 只加入一个紧凑因果测试与独立定向 CI，不增加个体特权、VM 指令、重试预算或者新的宿主修复规则。**这是工程的确定性续执行证据，并非个体主动备份、重新发明控制流或开放式演化**。全量 [#44524418089](https://github.com/iFrankStudio/OCEE/actions/runs/44524418089) 尚待结论。G0 GO、G1/G2 NO-GO。


### 2026-11-19 — S26A 跨家族继承工具的可恢复拒绝（CI 尚待原生验收）

- [S26 配对研究契约](./experiments/E001/DEV-S26-CROSS-FAMILY-PAIRED.md)与 [开发集配对分析工具](./experiments/E001/s26_paired_audit.py) 已提交；没有任何来自原生实验的 C/D CSV，不得声称 H26 已验证或 G1 通过。
- [S26A 原生负迁移测试](./crates/organism-seeds/tests/s26_foreign_family.rs) + [定向工作流](./.github/workflows/s26-foreign-family.yml) 已提交。测试由实际 P1 S19 活动 VM 生成可执行编码器，经按真实 WRITE 计费的跨 episode 导入转交 P2 S23 VM，比较同 world/protocol/job 的冷启动对照。要求异构 P1 报文先被 P2 个体拒绝而非 InvalidCode，再由它自行通过当前公开 P2 反馈重新特化/注册编码器、EXEC 发出真实 B/FOLD32 请求、结果独立核验且 B 只扣20 gas；失败继承成本必须计入。
- [S23 继承路径修订](./crates/organism-seeds/src/s23_p2_transfer.rs)：在已有 EXEC 的合法 Bytes 输出被当作 P2 结构之前，加入**个体内部的受计费检查**：至少3字节、HELLO 已学 marker、单个外层 tag=0x10 TLV 结构、内层五字段实际 tag 顺序与已学角色吻合。不满足就走原有冷学习分支，禁止直接进入可能抛 InvalidCode 的 TlvDecode / TlvLookup。这是研究者编写的受限容错图，不是活动个体自发修复。
- 本节记录的是**已提交的实验与可证伪断言，不是测试已经通过**。需先看 S26 定向 GitHub Actions 的 completed/success 与实际 A/B/导入 gas、工具版本，再记录结论；完整 workspace 在新修改上同样尚待核验。
- 即使 S26A 通过，也仅说明拒绝跨家族直接复用与可恢复重学；**C/D 均非同一冻结跨家族通用初始 VM**，不满足 E001 的跨家族正迁移/原语发现判据。下一步仍需统一初始个体+真实配对探索/记忆消融。G0 GO、G1/G2 NO-GO。


### 2026-11-19 — S25 全量 #44524418089 最终取消（独立核验）

- 通过 GitHub Actions 原生 jobs 查询确认 [S25 定向 #44524418058](https://github.com/iFrankStudio/OCEE/actions/runs/44524418058) 的 `mid-receive` job 为 `completed/success`，但 [S25 全 workspace #44524418089](https://github.com/iFrankStudio/OCEE/actions/runs/44524418089) 的 `kernel` job 为 `completed/cancelled`。**不能把 S25 的全量标为通过**；已确认的最近一次全量成功仍是 S24 的 [#44519428660](https://github.com/iFrankStudio/OCEE/actions/runs/44519428660)，113 项通过。
- S26A 针对性 Rust/CI 已提交，但尚无经原生日志核验的 completed/success；不要在新 workflow 出结果前报告 S26A 的 gas、CAS 版本、B 结果为实测成功。G1/G2 仍 NO-GO。

### 2026-11-19 — S26A 负迁移定向及后继全量 CI 已完成（独立复核）

- [S26A 定向运行 #44535284980](https://github.com/iFrankStudio/OCEE/actions/runs/44535284980)，head `6a987303`，GitHub Actions `foreign-family` job 和实际 Rust 测试步骤均为 **completed/success**。测试断言覆盖：真实 P1 S19 VM 产生并注册可执行工具；P2 S23 VM 对跨家族导入执行受计费验证，拒绝外来结构、重新特化并 CAS 替换；两个 P2 世界均成功，B 各扣 20 gas、结果独立核验，导入组 A gas 严格高于冷启动组。此处的成本差方向来自测试断言，**尚未从日志提取精确 gas 数字**，不得编造。
- [后继全量工作空间 #44535255224](https://github.com/iFrankStudio/OCEE/actions/runs/44535255224)，head `d1df6c58`，`kernel` job **completed/success**；`Run world and VM invariant tests`、S8 生命周期成本报告和个体 manifest 三个步骤均为 **success**。此结果是 S26A 后继代码的全量回归证据，不会倒填此前被取消的 S25 原运行。
- **能力来源与负面结论**：P1 与 P2 的初始活动程序不同，且外来帧结构检查由研究者编写；因此本结果仅证明跨家族错误工具可安全拒绝并重学，属于**负迁移成本**而非结构正迁移、通用协议发现或自主发明。S26 C/D 配对 CSV 及统一初始 VM 尚未完成，正式 E001 未启动，**G0 GO / G1、G2 NO-GO**。
- **下一执行检查点**：以一个冻结的跨 P1/P2 初始 VM 哈希构建原生 C/D 配对；仅迁移个体产生的对象/工具，逐条计费并记录世界审计；先做一对真实跨家族运行和工具移除反事实，再生成开发集 CSV 交由 `s26_paired_audit.py` 检查。不要复用两套不同的研究者程序冒充同源对照。

### 2026-11-19 — S26A 实测负迁移成本与 S26B 同源 VM 判别

- [S26A 定向 CI #44535284980](https://github.com/iFrankStudio/OCEE/actions/runs/44535284980) 的原生作业日志已独立复核：P1→P2 seed42、target world128；冷启动 **A 19,843 gas / 1,132 tick**，带 P1 错误工具继承 **A 20,045 gas / 1,137 tick**（其中写入导入成本 **62 gas**），因此可观察到 **+202 gas（约+1.02%）负迁移成本**。两组真实 B 各20 gas、独立 FOLD32 正确、P2 重新学习并 CAS 替换。此前“暂无精确 gas”由本条日志核验数字补充。不是跨语法正迁移。
- [S26B 同源 VM 提交 aeab984](https://github.com/iFrankStudio/OCEE/commit/aeab984616035b1fff44c7f271f5994144cb958d) 和 [定向 CI #44548600143](https://github.com/iFrankStudio/OCEE/actions/runs/44548600143)：**1 项核心 Rust 测试通过**。同一冻结的活动初始程序哈希在 P0/P1/P2×开发 seed7/42/99 共9个世界运行，使用实际公开 HELLO request/response，不向个体传 Family、私有 generator、隐藏 opcode、B 账本。P0 对照正常返回未分类，无 P1/P2 伪结果；P1 识别公开的 0x7e 前后分隔符、P2 识别通用 outer TLV tag0x10，并经世界 WRITE 持久记录。P0 A gas **456/456/457**、tick4；P1 **487/487/486**、tick5；P2 **533/533/533**、tick5；B 均0。相同哈希断言与快照重放成功。
- S26B 是**研究者播种的两种已知字节格式假说的有限选择**。它解决“必须有单个可测试初始程序入口”的前置障碍，但没有自主发明解析器、没有真正 C→B 工作，不能当成跨家族 H3 或开放式演化。S26B 全 workspace [#44548600138](https://github.com/iFrankStudio/OCEE/actions/runs/44548600138) 在本条撰写时仍须核验最终结论。
- [S26C 活动程序包提交 8634dc4](https://github.com/iFrankStudio/OCEE/commit/8634dc4b55261d9cb8b924aa3e1df2562988e6d5)：同样的封存 router + P1 S19/P2 S23 **两份相同预先安装的程序库**，让 root 根据公开 HELLO 自行受计费 WRITE(/self/active) 切换到专用程序，必须有真实 B FOLD32 与逐条审计。专用模块全部为研究者提供而且在两世界等额安装；**即使测试通过也只是受先验限定的自主选择**。定向 [#44549321018](https://github.com/iFrankStudio/OCEE/actions/runs/44549321018) 的结果尚待验收。
- G0 工程 GO；G1/G2 仍 **NO-GO**。后续关键是固定整个初始程序包并让它自行生成、验证、继承跨家族可用的工具，而非仅选择两份人工专家。


### 2026-11-19 — S26C 单一初始程序包的真实远端计算（已核验定向 CI）

- [定向 Rust CI #44549321018](https://github.com/iFrankStudio/OCEE/actions/runs/44549321018) **completed/success，1项核心测试通过/0失败**；对应 [提交 8634dc4](https://github.com/iFrankStudio/OCEE/commit/8634dc4b55261d9cb8b924aa3e1df2562988e6d5)，测试源码 [s26_dispatch.rs](./crates/organism-seeds/tests/s26_dispatch.rs)。**P1 和 P2 世界使用完全相同的 root hash** `03a2ca2e477b6d9985fd16e0ed457e67ceeafbb5c1d9789623821a343d7e3a46`，两种专用程序 S19 P1 / S23 P2 在两世界都同时预置并按实际 WRITE 计费，没有宿主按家族安装不同程序。root 使用公开 HELLO 结构证据判别，写入 /self/discoveries/framing-family，再在**活动 VM 内一次受计费 CAS WRITE(/self/active)**切换到匹配专用程序；世界内核清除旧 continuation，后续 tick 自主执行被选程序。
- 原生日志：world/protocol seed42，P1 **A 9,762 gas、133 ticks、B 20 gas**；P2 **A 21,833 gas、1,163 ticks、B 20 gas**。这两组 A gas **包含两份研究者预安装专用程序以及 router 的初始写入成本**，不可与未计安装成本的其它历史实验直接比较。二者真实 C→B 计算、独立 FOLD32、世界快照状态一致性、单次 VM 自主 active 切换、P1/P2 结果持久化的因果断言均通过。
- **先验来源审计**：这**不是一份单体新算法**，而是研究者先验的公共入口加两份已知协议专家的同源包，选择逻辑也由研究者给出；没有从 P1 创造出跨 P2 有用的新协议工具，没有 C/D 继承收益，更无开放式演化。其意义仅为排除后续“测试宿主按已知世界手动选专家”的混杂因子，建立同源执行与等初始能力的实验地基。
- S26B 独立定向 #44548600143 已通过，但其全量 #44548600138 随更新 main 的新代码推送成为 **cancelled**，不得写为通过；S26C 后继完整工作空间 [#44549320903](https://github.com/iFrankStudio/OCEE/actions/runs/44549320903) **尚待完成**。G0 GO；G1/G2 **NO-GO**。
- **下一真正决定性步骤**：在上述同源初始程序包基础上，实施由个体自己生成并在跨家族世界**功能性复用**的非字节模板工具（如经真实交互选择的通用校验/结果解析子程序），匹配 C/D pair 的 budget、seed、权限与初始化，移除继承工具作结构性反事实。若只是运行预置 P1/P2 专用库，禁止提升 G1 或 H3 结论。


### 2026-11-19 — S27 同源初始程序包的真实配对对照：Rust 通过，分析流水线修复中

- [S26C 完整 workspace #44549320903](https://github.com/iFrankStudio/OCEE/actions/runs/44549320903) 已经独立核验 **completed/success**：Rust workspace invariant、S8 cost、manifest 三步骤均通过，不能继续写成待核验。
- [S27 配对测试](./crates/organism-seeds/tests/s27_transfer_pairs.rs) 的第一轮 [Actions #44558035166](https://github.com/iFrankStudio/OCEE/actions/runs/44558035166)：**原生 Rust 1项通过，0失败**，用时274.17秒；但独立 Python CSV 审计步骤发生 FileNotFoundError，导致**整个 workflow 为 failure**。根因是 cargo test 默认在 crate 目录执行，而测试用相对路径 target/s27_cross_family.csv 保存指标、Python 却从仓库根目录读取。已通过 [CI 修复 022df157](https://github.com/iFrankStudio/OCEE/commit/022df15700171d473c003ef0e6d3554fc63f0ae3) 使用 `github.workspace` 绝对路径；**修复后的完整流水线尚待证据**，不能写成已通过。
- Rust 原生执行数据：**完全相同 root + S19(P1)/S23(P2) 初始程序包**，source world/protocol seed42，target P2 world128/protocol42。Target 无继承 C：**A 21,833 gas / 1,163 tick**。跨家族 D 携带 P1 自己生成的工具并保留 p1 原生命名：**A 21,895 gas / 1,163 tick**（真实导入 **62 gas**，额外 **+62**；P1 donor 工具**未被实际 EXEC**，不能声称 H3）。同家族 P2→P2 导入 D：**A 16,671 gas / 1,087 tick**（导入 **102 gas**），相对冷启动节省 **5,162 gas / 23.64%**；donor 工具真实 EXEC，冷启动有候选发现/测试，两者 B 各20。所有 source 和 target 真实 B 计算通过独立 FOLD32 验算与状态快照检查。
- 原生日志中用于 Python 跨家族审计的成对 C/D 行：source=P1、target=P2、两组成功1，A=21833/21895、B=20/20、发送字节1162/1162、ticks=1163/1163，导入工具 causal_tool_used 0/0，目标世界初始 state hash 相同。不得把同家族正对照误填进跨家族 H3 统计。
- **科学限制**：数据只来自匹配的一组开发 seed，个体能复用的是研究者提供的完整 P2 编码模板经过实例特化，不是自创新跨家族算法；P1→P2 工具未被消费，说明当前机制对该知识没有跨协议迁移效用。G0 GO、G1/G2 **NO-GO**；下一个真正研究点是 VM 内可生成、类型化、两家族都可消费的**协议无关功能子程序**，且要有移除工具的功能/资源反事实。避免继续用只共享文件、未调用的工具宣称迁移。


### 2026-11-19 — S27 全部定向流水线成功、配对 CSV 已归档

- 修复 CSV 工作目录问题后的 [S27 最终 CI #44559169797](https://github.com/iFrankStudio/OCEE/actions/runs/44559169797)：GitHub Actions `paired-evidence` job **completed/success**；Rust 真世界配对测试、独立 Python 配对审计、CSV artifact 上传三个步骤全部成功。原始 CSV [工件 14548366400](https://github.com/iFrankStudio/OCEE/actions/runs/44559169797/artifacts/14548366400) 已保存（GitHub 压缩 artifact SHA256 `cb7a32babcdd83e58b556e402b277795b4c9327696b99d8f4d4111b73c568369`）。具体方法和首轮失败的透明记录见 [S27 报告](./experiments/E001/DEV-S27-PAIRED-TRANSFER.md)。
- 独立 Python 输出：**P1→P2 跨家族，1个真实配对 seed**，C/D 成功各1，D−C 成功差0，声称 causal_tool_used=0，A gas 差 **+62**、B gas差0、发送字节差0、tick差0。与 Rust 原生事件审计所见的 P1 donor 工具未 EXEC 一致。S27 同家族 P2→P2 兼容继承节省 **5,162 A gas / 23.64%**，但 **不是**跨家族 H3。
- S27 新增核心测试是有效配对，不足以通过 G1：家族专家先验、未验证任何跨家族功能复用、未形成非模板结构创新，也没有正式预注册；G0 GO、**G1/G2 NO-GO**。后续应在功能性可迁移子程序上继续，而非只延长重复历史 CI。


### S27 审计回执修订的全量 CI 验收（2026-11-19）

- `main` 提交 [`43fc708`](https://github.com/iFrankStudio/OCEE/commit/43fc70805e530f44bc24a6f6e9400a6fbbae09ac) 将 `s27_transfer_pairs.rs` 的 `exec_seen()` 从仅见到 `Action::Exec` 收紧为还需同条世界审计 `result.code == Code::Ok`。
- 对应 [完整工作空间 Actions #44573987351](https://github.com/iFrankStudio/OCEE/actions/runs/44573987351) 已于 **2026-11-19 17:41 UTC completed/success**：`Run world and VM invariant tests`、`Report S8 lifecycle costs under original A quota`、`Print auditable development organism manifests` 均成功。该次是全量工作流，不应冒称单独重新运行 S27 的 CSV/独立 Python 审计；此前 S27 独立证据仍以 [#44559169797](https://github.com/iFrankStudio/OCEE/actions/runs/44559169797) 为准。
- **证据语义**：`causal_tool_used` CSV 字段当前至多证明成功的 `EXEC` 事件被审计观察到，**不证明工具对最终成功必要**。同家族节省 gas 与冷启动对照支持功能复用，但尚需严格的“保持其他导入/资源轨迹一致，仅移除或禁用工具”的反事实，才可强化因果归因。跨家族 P1→P2 的工具成功 EXEC 为 0，成本 +62 A gas，维持负迁移结论。
- 下一小实验优先在现有 S27 原生运行器增加真正同源、同计费导入、仅工具可用性不同的反事实（保留原始审计/失败行），避免引入新研究者专家模板；随后才研究跨家族可消费的通用子程序。**E001 未预注册，G1/G2 NO-GO**。


### S27B 2026-11-20 follow-up: sham schedule confound (development only)

- [S27 paired CI #44652186006](https://github.com/iFrankStudio/OCEE/actions/runs/44652186006) **FAILED** after 343.32 s: `paid but invisible tool must not improve runtime` expected sham A gas = cold A gas + import gas, but observed **21,839 vs 21,935** (difference **−96 gas**). This is a *new negative result*, not evidence of autonomous tool innovation.
- The sham tool is imported with the same P2 bytes/hash and equal WRITE import cost as same-family reuse but registered under an unconsumed name. A cold candidate object is still required. However, two extra import WRITE ticks alter scheduling/epoch boundaries and may alter resource waits. The exact cold+import gas/tick identity is **not justified** by matching candidate-path existence alone; do not claim the −96 gas is caused by tool usefulness or learning.
- [Full workspace run #44652186003](https://github.com/iFrankStudio/OCEE/actions/runs/44652186003) ended with its kernel job **cancelled**, not passed. It is not a full regression acceptance.
- [Source revision b3a90b3](https://github.com/iFrankStudio/OCEE/commit/b3a90b31a2bcee150e271f7dc3da3c84db11f26e) removes the invalid exact gas/tick equalities, records sham runtime gas and tick drift explicitly, and retains FOLD32, candidate-path, equal import cost and same-vs-sham assertions. **Revision CI not yet verified**. Next: verify its paired CI and inspect the printed drift; if further assertions fail, fix from native logs. Then design a schedule-matched placebo with identical pre-run tick/gas effects before making strong causal savings claims.
- Provenance: `EXEC(hash)` cannot distinguish imported code from an independently regenerated byte-identical program; use registry/candidate trajectories and avoid the label `causal_tool_used` as proof of necessary causation. P1→P2 positive transfer remains unsupported. G1/G2 **NO-GO**; E001 remains unregistered.


### 2026-11-20 — S27B 修订后的定向 CI 验收（开发集，非正式 E001）

- 已通过 GitHub Actions API 直接核验 [S27 配对运行 #44659637319](https://github.com/iFrankStudio/OCEE/actions/runs/44659637319)：head [`b3a90b31a2bcee150e271f7dc3da3c84db11f26e`](https://github.com/iFrankStudio/OCEE/commit/b3a90b31a2bcee150e271f7dc3da3c84db11f26e)，workflow **completed/success**；`paired-evidence` job 中原生 Rust 配对测试、独立 Python 配对审计及工件上传三个步骤全部 **success**。归档工件 `s27-cross-family-paired-dev`，artifact ID `14596065150`。此前检查点所称“修订 CI 未核实”由此更新为已核实。
- 同 SHA 的 [完整工作空间 #44659637322](https://github.com/iFrankStudio/OCEE/actions/runs/44659637322) 为 **completed/cancelled**，不能算全量回归通过；此处只承认定向 S27 流水线验收。该运行基于 Rust 修改 SHA，而后续文档提交 `771895c` 不改变 Rust 代码。
- 定向成功仅证明当前断言满足，**尚未从原生日志提取修订后的 sham 调度漂移数值**；不应将先前失败的 `sham=21,839` 直接冒充新运行结果。`same` 与 `sham` 的导入成本相等，但额外 WRITE tick 仍会影响 epoch 调度；`gas(same)<gas(sham)` 不能在没有调度匹配的情况下单独作为严格因果估计。`EXEC(hash)` 也不能区分继承执行与独立重新生成的同哈希代码。
- 下一研究任务：读取 #44659637319 原生 `S27 sham_control` 日志/工件，提取 cold/sham/same 成本和 tick；建立初始 tick、gas、epoch 边界严格匹配的可消费/不可消费工具对照，再探索真正跨 P1/P2 的协议无关工具复用。不要为通过实验植入正确算法模板。**G0 GO；G1/G2 NO-GO；E001 未预注册。**


### 2026-11-20 — S28 受先验限定的跨家族通用可执行工具复用，原生实测通过

- [研究设计与完整失败链](./experiments/E001/DEV-S28-CROSS-FAMILY-GENERIC-UTILITY.md)、[S28 Rust 根程序](./crates/organism-seeds/src/s28_cross_utility.rs)、[四轨迹因果测试](./crates/organism-seeds/tests/s28_cross_utility.rs)、[定向 CI #44670645988](https://github.com/iFrankStudio/OCEE/actions/runs/44670645988) **completed/success，1 passed 0 failed（218.17s）**。之前 [#44669843136](https://github.com/iFrankStudio/OCEE/actions/runs/44669843136) 和 [#44670196068](https://github.com/iFrankStudio/OCEE/actions/runs/44670196068) 是真实失败，不得隐藏：后者发现 sham 独立生成同哈希程序而版本 WRITE `Conflict` 被错误当作致命失败；研究者修复 [e7f515a](https://github.com/iFrankStudio/OCEE/commit/e7f515a12d338dbb7870ceb55bb4ffdf4f4593d7) 仅将已存在不可变版本的 Conflict 视为可恢复。
- **首次已核验的协议无关程序跨家族实际 EXEC**：Source P1 活动 VM 在公开作业字节上将研究者预置的 U32 模板通过 `RewriteOp` 改写为 `Len(Bytes)`、内容哈希封存并注册、实际 EXEC，通过后继续真实 C→B；Target P2 使用**相同 root、相同 S19/S23 预安装专家库**，继承此 P1 生成的字节长度程序，在切换 P2 专家前真实 EXEC，返回正确后继续真实 C→B。source/target root hash `a12ad82a5ab980eb14f003ea2410f7263a314ac920af4ef4e3553580eba6eca0`，工具 hash `337be40be6f438c015af1f21750325b76654ccac010628c2a0fe28d08e9d81cc`。
- target P2 world128/protocol42，实际总 A gas：**cold 22477**、**inherited 22349（import24）**、**same-cost sham 22486（import24）**、**wrong-output poison 5366（import24，未执行 B）**；D−sham **−137 gas**（约0.61%），D−cold **−128**（cold 不保证等写入调度，优先比较 sham）。cold/sham ticks 1174、inherited 1170；冷、inherit、sham 的 B gas 都是20，独立 FOLD32 正确；poison 虽真实 EXEC、却错误返回0，根 VM 拒绝切换，B gas0。**只在任务成功的世界之间比较 A 净收益**。
- 同内容 hash 的冷生成与导入继承必须由动作和版本证据区分：sham 已存程序版本，活动根仍尝试自行生成同一程序，WRITE 收到 Conflict 并按明确策略采用，不能将 sham 的 EXEC(hash) 计为 donor 因果贡献。源 P1 VM 生成与目标 P2 VM 调用均经审计验证，不是主持者手动 EXEC。
- **判据仍 NO-GO**：通用算子、模板、修改位置、接入 B 工作的长度12校验与 P1/P2 专家预设均来自研究者；单开发种子、单功能。不能将受先验限定的**功能迁移**称为开放式演化、自主发明或 H3 确认性通过。G0 GO，G1/G2 NO-GO。S28 代码 SHA `da96e136` 的 workspace 全量 CI 状态仍须独立核验。
- 下一突破口：将 `Len` 唯一候选替换为有限多个 VM 可组合的通用算子策略，要求个体**从新的公开验证任务/反馈中选择**、生成并交叉验证，最小化研究者先验；在 P1→P2 目标跨不同字节长度、不同随机种子与任务类型验证，不得把 `U32(12)` 目标作为可泛化语义。


### 2026-11-20 — S29 公开反馈选择的三算子真实跨协议验证（原生 CI 成功）

- [S29 完整研究记录](./experiments/E001/DEV-S29-EVIDENCE-SELECTED-OPERATORS.md)；[Rust 活动程序](./crates/organism-seeds/src/s29_public_transform.rs)、[原生测试](./crates/organism-seeds/tests/s29_public_transform.rs)、[GitHub Actions #44673328957](https://github.com/iFrankStudio/OCEE/actions/runs/44673328957) **completed/success，1 passed、0 failed、276.42秒**。首次 [#44673179538](https://github.com/iFrankStudio/OCEE/actions/runs/44673179538) 因测试代码 Rust 所有权错误 E0382 编译失败，通过 [4be5024](https://github.com/iFrankStudio/OCEE/commit/4be5024a2dd2a89595b0aada08a6a9d078cb0043) 修复，无修改世界 seed/实验预期。
- 世界早已发布的 `/public/E001/transform` 包含两组标注样例及 held-out 输入；S29 用同一个冻结初始 root 在真实活动 VM 中通过 `Len / XorFold / ByteAt(0)` 三候选原语对两个样例逐一比较，选择合适算子，通过 `RewriteOp` 构造不可变代码版本、受费 WRITE 注册、真实 EXEC 两例和 held-out，存储预测；研究端只在完成后用私有 oracle 校验，不把隐藏规则、seed、预期 held-out 输出传给活动 VM。根程序继续现有 S28 长度门控和 S26C P1/P2 远端专家，因此**不能把所有 B 能力归因于本次新算法选择**。
- 三组 P1→P2（protocol seed42、不同工作 world seeds）：source42→target129 选 `Len`，目标 P2 **A 23626 / ticks1183 / import25 / B20**；source43→target130 选 `XorFold`，**A 23633 / ticks1183 / import26 / B20**；source44→target131 选 `ByteAt`，**A 23630 / ticks1183 / import26 / B20**。三种工具 hash 各不相同，源 P1 实际生成/写入，目标 P2 三次成功 EXEC 且不重新生成，held-out 预测全部独立正确，远端 FOLD32 结果全部独立正确；初始 root hash 一致。
- 公平性：P2 world129 的可见注册 D 与相同程序字节、相同两次导入 WRITE 但不可见的 sham，两组导入均25、ticks 均1183；**D 23626 gas / sham 23780 gas = D−sham −154 A gas（约0.648%）**，sham 自己重新选择相同算子并在版本 WRITE 遭遇合法 Conflict。错误语义 XOR 工具迁入 target LEN 的 P2 world129，工具虽通过实际 EXEC 却未通过目标样例，**A6233 / ticks10 / B0**，停机无结果；此时不能假称“自动修复”，恢复机制有待研究。
- **科学边界**：实现的是研究者提供的有限三个算子、已知修改槽位、枚举顺序和公开样例反馈下的**任务依赖程序选择 + 跨协议可执行继承**，不是超出候选的新算子/结构创造。样本数有限，目标标签及远端专家来自环境/研究者；正式 E001 未预注册。**G0 GO、G1/G2 NO-GO**。最新完整工作空间 [#44673328915](https://github.com/iFrankStudio/OCEE/actions/runs/44673328915) 尚待核验，不能用本次定向 CI 代替。
- **下一优先问题**：当继承程序在目标公开样例下失败时，目前 fail-closed；研究“主动拒绝失配旧知识 → 重新选择其他算子 → 保存新版本 → 更新注册引用”的受计费修复，须与可见继承和等时序 sham 对照配对。随后测试需要原语组合而不仅是一元算子枚举的新任务。


### 2026-11-20 — S30 原生验证：两节点组合程序跨家族复用、失配后自主替换旧工具

- [S30 实验记录](./experiments/E001/DEV-S30-COMPOSED-CROSS-FAMILY-REPAIR.md)、[活动 VM 源码](./crates/organism-seeds/src/s30_composed_transfer.rs)、[因果测试](./crates/organism-seeds/tests/s30_composed_transfer.rs)，[定向 Actions #44677074994](https://github.com/iFrankStudio/OCEE/actions/runs/44677074994) **success，Rust 1/1，94.08s**。前置失败 [#44676720789](https://github.com/iFrankStudio/OCEE/actions/runs/44676720789)、[#44676860088](https://github.com/iFrankStudio/OCEE/actions/runs/44676860088)、[#44676983659](https://github.com/iFrankStudio/OCEE/actions/runs/44676983659) 都是静态区块参数拼接错误，后续精确图边诊断和修订解决；没有篡改模拟规则或挑选更容易的种子。
- **S30 新能力并非 S6 的重复**：将早已验证的 S6 三原语×两个二元运算形成 18 个受限组合的原生搜索，接到所有世界**完全相同的 S28/S26C root + 预置 P1/P2 专家库**，增加对携带程序的目标侧双标签再次验证、失配后的真正搜索、旧工具注册表 **CAS v0→v1**，以及用目标 seed 实际产生的不同 `transform.held_out_input` 做额外无答案输入预测。不是宿主查 hidden rule 后挑程序，P1/ P2 均经内核计费的 Exec、Write 审计。
- P1 seed1→P2 seed19：目标 A **24,066** / ticks **245** / 继承导入 **29** / B20；P1 seed10→P2 seed28：目标 A **24,063** / ticks **245** / 继承导入 **29** / B20，初始 root hash 相同，继承的是两种不同内容哈希的多节点程序。两组来源/目标独立 held-out 与额外目标特异输入预测、远程 FOLD32 全部正确。
- **等额、等起步时序的假对照**（P2 world19）A **24,714**，D 正常继承 A **24,066**，二者 import29，D−sham **−648 gas（约−2.62%）**，tick 245 vs 250；sham 复用哈希不等于来源继承，真正重新执行了探索。负迁移恢复：错误组合程序导入 target P2 world19，真实 EXEC 后被公开标签拒绝，VM 搜索出正确程序并 CAS v0→v1，结果 A **24,831** / **251 ticks** / B20，全部后续功能通过。相对 S29 错误语义仅失败，本次是有实际因果轨迹的恢复。
- **重要可比性**：S30 全配对采用 A quota=100,000 gas/epoch（早期 S28/S29 使用12,000），不能跨实验拿 gas/ticks 算性能趋势或宣称无界适应。结构语法、18 候选序列、回退/修复策略和 P1/P2 专家全部研究者预设；两配对不足以支撑统计显著性。**G0 GO，G1/G2 NO-GO；E001 未预注册。** 完整 workspace CI 另行验收。
- 下一真正研究门槛：减少固定三算子/两组合模板先验，检验任务随 episode 改变时是否能**自主提出、组合、验证**候选新图，并将选中的功能工具用于实际任务决策/通信，而不是仅为下游预置专家提供前置门控；还需跨多协议实例、资源极限、未见边界输入验证。


### 2026-11-20 — S31 首次原生实测：VM 所生成程序的输出进入真实 C→B RemoteEval 数据路径

- [完整 S31 实验记录](./experiments/E001/DEV-S31-CAUSAL-REMOTE-INPUT.md) / [活动根与两份协议专家](./crates/organism-seeds/src/s31_causal_remote.rs) / [原生反事实](./crates/organism-seeds/tests/s31_causal_remote.rs) / [GitHub Actions #44685083680](https://github.com/iFrankStudio/OCEE/actions/runs/44685083680) **completed/success，单核心原生 Rust 1 passed / 0 failed / 50.63s**。实现与测试 SHA 9b47efa10a004017dae2b1f091ca00d70766de16，后续文档不修改 Rust 测试。
- **消除真实远端请求的一个人工数据常量**：S19 P1 专家原来硬编码 [17,0,0,0,3,0]，S23 P2 专家硬编码 [3,0]。S31 修改专家：必须经真实 WorldCall::Read 消费同一份 /self/work/remote-count-le；这个对象由根活动 VM 使用 S28 研究者模板经真实 RewriteOp、不可变 WRITE、受费 EXEC 的 Len(Bytes) 程序计算 Len(values_le)，再经 Div(...,4)、PackU16Le 和受费 WRITE 得到。所有家族专家均不含固定 count3 字面量作为实际请求来源。即便曾经的 S30 多节点工具继续独立学习，真正进入 B 参数的是 **S28 生成的通用 Len 程序结果**，不能说 S30 复合程序已经直接控制 B 运算。
- 同一初始 root hash **398d412d7d5629f14a20289385e278f7073f6a3bc29848341a99a979f6e00be5**，两套专家库等额安装；P1 source seed1 自主 S30 生成的工具 hash ccbec864ef8a002aa15e07a541cfca57200fa8770f51020274f1b1d359aa43c5 真实导入 P2 seed19，且该工具仍被 P2 的目标组合验证使用。原生审计确认根 VM 的 Len 成功 EXEC **先于** prepared-count WRITE，后续专家成功 READ，原始 C SEND 可由所在模拟服务的协议解码器解析，得到 RemoteEval 的 count3 + 原始12字节 values_le。P1 **A12,893 gas / B20**；P2 **A24,289 / B20**，独立 FOLD32 成功，快照哈希重载一致。
- **严格匹配的因果反事实**：两份相同 P2 world19、相同 donor 导入，root 自主切换完成后、B 尚未执行时先断言世界 state hash 一致；再在两臂分别通过研究者**实验干预**对同一对象进行一次正常、CAS expected_version=0、相同2字节长度和**各3 A gas**的世界 WRITE，唯一差异是保留 count3 vs 改写成 count2。控制组实际发送正确 count3 + values_le，最终 **A24,292 / tick248 / B20**；篡改组实际发送错误 count2 + 完全相同 values_le，B 原生返回 **BadBody**、**B gas0**，无合法远程结果，轨迹 **A14,482 / tick110**。低 A 是失败提前终止，非性能提升。这里篡改是宿主控制的因果消融而非个体自主攻击/修复。
- 该实验为跨家族共享工具数值成果进入真实远程工作输入提供强于“已 EXEC/已封存”的**实际 on-wire 因果证据**。但 Len 模板、4字节 U32 字宽、协议专家、完整 S30 学习/修复图均是研究者先验；B 仍是**本地确定性模拟服务**，不是现实互联网；单开发配对+一次反事实不能升级正式 E001/H3，更不等于赛博生命已诞生。**G0 GO；G1/G2 NO-GO，E001 未预注册。**
- [同 SHA 完整 workspace CI #44685083679](https://github.com/iFrankStudio/OCEE/actions/runs/44685083679) 目前仍需核验最终结论；最新 S26B/C、S30 与 S31 定向 CI 通过，不能用它们冒称全量工作空间通过。历史 [S30 workspace #44677074963](https://github.com/iFrankStudio/OCEE/actions/runs/44677074963) 最终为 completed/cancelled，并非成功。
- 下一关键方向：让已有 S30 活动 VM 从输入/输出例子合成的 **多节点组合程序输出直接决定远程任务参数/操作数**；同时在更广泛任务大小、不同协议实例与错误学习工具下验证恢复，避免“只把研究者播种的 Len 插入数据链”被误读为开放式程序创新。



### 2026-11-20 — S32：跨家族学得多节点程序结果真实决定远程 B 操作数
- [完整实验记录](./experiments/E001/DEV-S32-COMPOSITE-REAL-B-OPERAND.md)；[VM 实现](./crates/organism-seeds/src/s32_composite_b_operand.rs)；[原生对照](./crates/organism-seeds/tests/s32_composite_b_operand.rs)；[定向 CI #44686613065](https://github.com/iFrankStudio/OCEE/actions/runs/44686613065) **completed/success，1 passed/0 failed/84.59s**。首次 [#44686476742](https://github.com/iFrankStudio/OCEE/actions/runs/44686476742) 静态类型失败，修订 [e619b212](https://github.com/iFrankStudio/OCEE/commit/e619b212ddbd9faefe3c2914431f577c7df7810c) 修正 WorldCall carried U32/feedback Bytes 顺序后成功。
- 冻结初始 root hash `ad0e5ab7840e26c464442fc4283accc098e04f113bd879df20542856b291b39d`，研究者预给 S30 18组合搜索、S31 Len 与两份 P1/P2 专家。P1 source seed1→P2 target19 学得图输出第四 U32 **52**；source10→target28 输出 **35**。目标 P2 两组 A **24,493** / ticks **250** / B **24** / donor import29，真实 SEND 载有四操作数，远端结果与独立 fold32 一致。程序通过真实 WRITE 和 EXEC 产生，而非 host 计算。
- 严格匹配反事实：干预前两个 P2 world19 state hash 完全一致，两条均经单次16字节 CAS 写入收费**各3 gas**，仅翻转第四 U32 的1 bit；两条 B 均成功、B gas均24、总A均24,496，真实答案 **1,534,416,407→1,534,416,415（+8）**。生成组合工具的输出**首次直接影响 B 数学答案**；不能把研究者干预算成个体自主修复。
- 错误旧程序导入 P2 world19，真实样例重检→18候选重学→CAS registry v0→v1，最终第四值52、B24、A25,259、ticks256。研究者预置的语法、任务追加规则、ABI、协议专家仍不可称为自发创造；两个开发 seed 对不支持统计确认。**G0 GO，G1/G2 NO-GO**，正式 E001 尚未预注册。完整 workspace 需独立验证。


### 2026-11-20 — S33 原生实证：从固定组合算子选择迈向有界结构深度选择
- [S33 完整研究记录](./experiments/E001/DEV-S33-ADAPTIVE-STRUCTURAL-DEPTH.md) · [VM 搜索/拓扑代码](./crates/organism-seeds/src/s33_adaptive_depth.rs) · [原生因果测试](./crates/organism-seeds/tests/s33_adaptive_depth.rs)。首轮 [CI #44689632213](https://github.com/iFrankStudio/OCEE/actions/runs/44689632213) 因新公共任务 Read ACL 返回 Denied；研究者只允许明确命名的 `/public/E001/compose-depth` 路径，不开放任意 public 读写；[CI #44689804452](https://github.com/iFrankStudio/OCEE/actions/runs/44689804452) 已通过；追加全部18个浅层候选确实耗尽的断言后，**[增强原生 CI #44690352743](https://github.com/iFrankStudio/OCEE/actions/runs/44690352743) completed/success，Rust 1 passed / 0 failed / 112.87s**。
- S33 测试环境在每个世界初始化时由研究者安装只读公共两例标签任务（不自动成为普通世界任务），隐藏函数按 world seed 选规则：偶数只执行既有 S6 两一元+一二元组合；奇数需在此基础上追加 Len(input) 再 Add。活动 VM **不知道 seed 及隐藏规则**，仅真实 READ 公开两个输入/输出样例。相同初始 root `23a7f9d7bc49a6c77b02fe0d6d0beb06d862c63f721786b3bd05dac5e0911950`，程序在研究者预给的 **18浅层 + 18深层共36有界候选**中逐一实际 RewriteOp/WRITE/EXEC，选中后继续 S32 的跨家族共享真实 B 第四操作数路径。两类拓扑本身由研究者提供，未出现任意新图结构发明。
- P1 seed1→P2 seed19：正确生成真正的深层 **6条指令**图，程序 hash `ba26376fb3a4613f0f0090125ef1c8349993c965087792c068a302b3a143745b`，import32 A，P1 A27,785，目标 P2 **A24,833 / 250 tick / B24**。P1 seed10→P2 seed28：正确选择浅层 **4条指令**图，hash `81cd576411f67e85c2aa821146613e2db1f10dc5ff51e7c04ad92b12ee428c95`，import29 A，P1 A20,979，目标 P2 **A24,822 / 250 tick / B24**。同初始 root、不同实际内容哈希的图，目标 P2 重新验收自己的标签并在新输入中生成真实远端 FOLD32 操作数，未重新生成已继承的版本；实际 C wire 和独立 B result 均经原生核验。
- 关闭深层结构、保留相同公共深层任务的 P2 world19 **A20,614 / 44 tick / B0**；增强断言确认尝试耗尽所有**18个浅层候选的真实版本写入**，不是中途 trap/停止导致的虚假负例。等成本可见继承 D **A24,833** vs 相同源程序字节但注册键不可见的 sham **A39,830**，两组导入均32 A、B均24，净省 **14,997 A gas**，D tick250 vs sham291；只可作该开发配对同起跑条件下的搜索复用收益，不可称无调度混杂的泛化成本证明。错误浅层程序导入深层世界，VM 目标双标签拒绝/搜索深层/CAS 注册 **v0→v1** 后真实 B成功，**A39,924 / 292 tick / B24**。
- 科学边界：世界公共深度任务由**测试宿主注入**，新只读 ACL 为受控开发扩展；18+18 结构和搜索序列、U32 ABI、P1/P2 专家、S32 把学习程序输出追加为第四操作数的策略全部由研究者固定。仅两个探索性 seed 配对 + 一组 sham/结构消融/错误恢复；不支持开放式演化或正式 E001 H3。**G0 GO；G1/G2 NO-GO。** 最新完整 workspace CI [#44690352570](https://github.com/iFrankStudio/OCEE/actions/runs/44690352570) 仍在执行，不能把定向成功冒充全量回归成功。
- 下一研究门槛：在保持严格代码静态验证、资源计量和真实因果对照的前提下，逐步降低两种研究者预置拓扑的先验，开放可组合任意深度/边的受限类型化语法，研究选择搜索预算与停止策略；另需跨多种 seed/任务、未知协议家族和真正外部服务做能力迁移，而非只用固定的模拟世界。


### 2026-11-20 — S34：同一初始骨架的原生 VM 增量图构造（三深度）与真实远程 B 因果路径
- [完整 S34 原生记录](./experiments/E001/DEV-S34-INCREMENTAL-GRAPH-GROWTH.md) · [图生成器](./crates/organism-seeds/src/s34_incremental_depth.rs) · [通用 VM 扩展原语](./crates/organism-vm/src/lib.rs) · [跨家族/消融测试](./crates/organism-seeds/tests/s34_incremental_depth.rs) · [**定向原生 Actions #44693172156**](https://github.com/iFrankStudio/OCEE/actions/runs/44693172156) **completed/success：VM 独立编辑器 1/1 + S34 世界实验 1/1（126.57s）**，所验收代码 SHA [fa45749](https://github.com/iFrankStudio/OCEE/commit/fa45749a9cce826f86b5f0f0fdb532b7bd7edde0)。初版 VM 单元测试 E0425 漏辅助工具与随后延伸代码 hash/WRITE 字节不一致产生的 InvalidCode **均被保留为真实工程失败**，修复未改内核校验。
- S33 仅选择两个研究者预制完整拓扑；S34 新增可计费 `Op::AppendInstructions(source,block,serialized_instructions,return_id)` 作用于已通过全静态校验的程序 Return 区块，返回新的规范序列化代码，完整验证类型/寄存器引用/大小/控制流，拒绝不合法编辑；核心单测涵盖多类失效和合法扩展。活动 VM 从**一个4条指令的共同初始图**、研究者给定的18种基础算子和最多2层 `Len(input);Add(acc,len)` 类型化片段，逐一构造54候选并基于两个公开输入/输出标签决定采用0、1还是2层；不是宿主预先给三个完整可执行模板。初始 root hash 在P1/P2三个来源+三个目标世界均为 `18e02a10bb3d641701bf5fa7908cd4b1d1f2ae15056dc7ec794e1cf6c203a5b8`。
- P1 seed1→P2 seed55 **0阶段/4指令**：来源 A13,526、P2 **A24,605/B24/tick250**、导入29 A，最终工具 hash `ccbec864ef8a002aa15e07a541cfca57200fa8770f51020274f1b1d359aa43c5`。P1 seed19→P2 seed73 **1阶段/6指令**：来源 A22,886，P2 **A24,620/B24/tick250**、导入32 A，hash `ba26376fb3a4613f0f0090125ef1c8349993c965087792c068a302b3a143745b`。P1 seed37→P2 seed91 **2阶段/8指令**：来源 A32,889，P2 **A24,625/B24/tick250**、导入35 A，hash `b66d0084a3106dafbee2ae2426404c5d6c016c7016a08baf23ff13e920647931`。三组均跨家族真实导入、目标双例再验收/未见输入 EXEC、真实封存第四 B U32、独立 Len 生成 count4、专家发送 C 帧、B 计费24并独立 fold32 正确。
- 限制最多1追加阶段的 seed91 P2：真正尝试完**全部36个**版本 WRITE 仍 **A26,135/tick80/B0**，不属于提前故障。两阶段正确可见继承 P2 **A24,625/tick250/B24** vs 同版本导入费35的不可见 registry sham **A44,926/tick327/B24**，节约 **20,301 A gas**。错误一阶段知识导入两阶段 P2，真正目标反馈重学/受费 CAS registry v0→v1 后继续正确 B：**A45,019/tick328/B24**。
- **科学边界**：54 候选、最大2追加阶段、片段操作和搜索顺序、两份协议专家及 FOLD32 工作 ABI 均为研究者预置；开发性两标签任务由实验宿主提供，只涉及本地模拟 C/B 服务，非开放式发明、无限递归程序生长或预注册 E001/H3。**G0 GO；G1/G2 NO-GO。** 与本次代码对应的全量 workspace [#44693172200](https://github.com/iFrankStudio/OCEE/actions/runs/44693172200) 尚需独立核验；不要用定向1/1冒充全量通过。


### 2026-11-20 — S35 语义歧义复现与公开反例纠正：防止真实 B 成功掩盖学习错误
- [S35 完整研究及原生结果](./experiments/E001/DEV-S35-COUNTEREXAMPLE-AMBIGUITY.md) · [活动 VM 第三标签验证](./crates/organism-seeds/src/s35_counterexample.rs) · [因果对照测试](./crates/organism-seeds/tests/s35_counterexample.rs) · [**原生定向 CI #44695944146**](https://github.com/iFrankStudio/OCEE/actions/runs/44695944146) **completed/success，Rust 1/1 / 136.54秒**，代码 SHA [0a5cc6f](https://github.com/iFrankStudio/OCEE/commit/0a5cc6fcf0f78114d9cb588b8893228f3f5bc254)。首次 [#44695753225](https://github.com/iFrankStudio/OCEE/actions/runs/44695753225) 编译和世界执行正确，但测试错误地把后续独立生成的 S28 Len 版本算成搜索候选；修复计数区间后通过，未改学习行为或任务内容。
- **可构造的真实假泛化**：给研究者预置的两公开样例 `[1]`、`[2,0]`，三原语 Len、XorFold、ByteAt 输出都一致；旧 S34 学习器选 `Len+Len` 等价程序、**第四 B 操作数10 而隐藏规则应为48**，依然正常远程 B FOLD32（B24、A25,034）。因此仅凭真实 C wire/B 算术正确不足以声明所学规则语义正确。这一失败不是纸上推理，而是旧控制在原生世界真实完成 B 的实测。
- S35 保持同54候选、三阶段增量图和 P1/P2 专家，新增**精确白名单只读** `/public/E001/compose-counterexample`，活动 VM 在两个标签通过后才按需 READ 环境提供的第三个公开标注 `[7,8,9]` 并真实 EXEC 候选。失败继续搜索；已继承程序也必须同样第三次验收，错误继承重新搜索并按已有 CAS 注册替换。缺失挑战时按研究者既定策略 **fail closed**、B0。挑战标签由研究者环境提供，非个体自行查询/发现，不能视作无监督环境探索或开放式发明。
- 初始 root hash 在所有来源 P1/目标 P2 世界保持 `f8467165e6acb3fdbef100abafb3921e7d1052134b340e73afa8611f927551c1`。P1 seed1→P2 seed55 **0阶段**目标 A24,991/B24/导入29；seed19→73 **1阶段**目标 A25,008/B24/导入32；seed37→91 **2阶段**目标 A25,015/B24/导入35。来源候选 WORLD WRITE **2/20/38**（不计后续单独 Len 工具），挑战 READ 来源各2、目标各1；三组实际目标未标注输入、B 真正 FOLD32 与快照重载正确。
- **旧两样例知识的跨家族拒绝与修复**：旧 P1 活动 VM 生成错误但前两标签拟合的程序，导入新 P2 seed55（import29）；目标仍需第三标签，实际驳倒旧程序并在本地搜索、CAS registry **v0→v1**，正确第四操作数恢复**48**，最终 **A26,324 / 264 ticks / B24**，挑战 READ 共3次。缺失证据世界 **A7,785 / 12 tick / B0**，不假造结果。
- **等成本、同初始状态假注册表**（两阶段 P2 seed91）：两臂导入字节/付费相同 **35 A**，可见继承 **A25,015/tick252/B24**，隐藏注册位置 sham **A45,461/tick332/B24**，净节约 **20,446 A**（约45.0% sham 总 A），双方真实 B 正确。只可归因于避免同设置下的候选重搜，不得推广为普遍性能优势。
- 科学边界：第三标签为研究者提供的**额外监督信号**，并非 VM 自主构造信息增益最高的环境查询；两条不足、三条足够仅在此预设计别名任务成立，未进行统计确认或真实互联网验证。结构、搜索和修复算法及专家仍研究者先验。**G0 GO；G1/G2 NO-GO。** 同 SHA 完整 workspace [#44695944307](https://github.com/iFrankStudio/OCEE/actions/runs/44695944307) 另行核验，不以定向成功代替。
- 下一有效研究突破点 S36：让个体针对多个仍可行假设在可访问环境中**自行选择有区分度的探针输入**，而非研究者预先给定第三标签；必须将输入请求、环境输出、试错资源成本和未知输入判据完整记录，同时区分环境本身提供答案与个体主动选择何时/问什么。


### 2026-11-20 — S36 原生突破：主动选择区别性输入与环境交互，缓存单次查询证据用于跨家族纠错
- [完整 S36 开发研究](./experiments/E001/DEV-S36-ACTIVE-PROBE-LEARNING.md) · [活动 VM](./crates/organism-seeds/src/s36_active_probe.rs) · [内核受限 Query](./crates/world-kernel/src/lib.rs) · [跨 P1/P2 与对照](./crates/organism-seeds/tests/s36_active_probe.rs) · [**原生定向 Actions #44697820767**](https://github.com/iFrankStudio/OCEE/actions/runs/44697820767) **completed/success，Rust 3 passed / 0 failed / 119.97s**，验收代码 SHA e0e7bf7。初始 root 全家族同 hash `0c4a108457eb67dcc5c86c26d0b3528a376e9139dd6a2e0ae9a5ddf232410a37`。
- 与 S35 预先 READ 第三条公开标注不同，S36 普通世界仅公布**两条可能语义混淆的训练样例**。活动 VM 从研究者给的 `[1]`、`[7,8,9]` 两个候选输入中，按 Len 与 XorFold 的模型预测是否分歧来选择实际探针：第一例无分歧，第二例 Len3/XorFold6 有分歧，因此发出真实、由内核记录的 `WorldCall::Probe` / `Action::Probe{input:[7,8,9]}`；输入在动作发起前无标签。内核仅开放 task_id 精确匹配的 S36 本地模拟环境，输入1–8字节，每世界只成功查询一次，受费52 A，并在 probe_count 状态、snapshot 和 audit 固化。VM 付费将得到的 TransformExample 写到 `/self/evidence/s36-active-probe`；后续候选复用本次证据，继承程序也不能跳过新环境的实际探测。
- 三深度 P1→P2：0阶段 source1→target55（P1 A14,502，P2 **A25,445 /254 ticks/B24**，导入29 A）；1阶段 source19→target73（P1 A23,868，P2 **A25,462/254/B24**，导入32）；2阶段 source37→target91（P1 A33,877，P2 **A25,469/254/B24**，导入35）。来源每组实际版本搜索2/20/38，真正查询各一次并收费52 A，目标独立查询各一次且正确使用 P1 真实导入的不可变程序作为真 B 第四操作数，未见数据 oracle、原生 C/B 与快照均正确。
- 两标签旧控制仍真实 B24，但第四操作数 **10 vs 正确48**（A25,031），展示协议/B 成功与语义正确的区别。错误旧 P1 工具虽然通过两标签，S36 P2 一次主动 Query 后识别失配/本地重学/CAS registry **v0→v1**，恢复 B24（**A26,776 /266 ticks**）。查询预算预先占满时 VM 探测遭内核 Quota 并 fail-closed **A8,151/tick13/B0**；直接接口测试有 Denied/BadRequest/Ok/Quota与快照覆盖。更换探针建议顺序，VM 会优先使用首次有区分度的输入，真实 B24。
- 同导入35 A的可见继承 vs 不可见注册 sham：P2目标 **A25,469/tick254/B24** vs **A45,914/tick334/B24**，节约 **20,445 A gas**，双方都真正主动探测一次而不是仅凭复制哈希判断继承。
- **新增动作编译回归必须承认**：[首次完整 workspace #44697820771](https://github.com/iFrankStudio/OCEE/actions/runs/44697820771) 与 [S28 #44697820921](https://github.com/iFrankStudio/OCEE/actions/runs/44697820921) 因旧 S28 测试诊断 `match Action` 未覆盖 `Probe` 编译 E0004 失败；[667f9afd](https://github.com/iFrankStudio/OCEE/commit/667f9afd7c8ab804b3352864060d28f1081c16c3) 仅补诊断 enum 分支，修复后的 S28 [#44698286230](https://github.com/iFrankStudio/OCEE/actions/runs/44698286230) 与完整 workspace [#44698286285](https://github.com/iFrankStudio/OCEE/actions/runs/44698286285) 需另查实际 CI，不能用S36定向成功冒充回归完成。
- **科学界限**：仍是两个研究者预设的假设/输入、单次可信本地查询、封闭54候选、S30 预置失配恢复、固定协议专家与 B 模拟器；并非自主构造信息增益最优输入、开放式自我演化、实际互联网自动适配或 E001 H3 确认。当前缓存没有任务指纹/认证，任务更替/伪缓存是下一项 **S37** 最有价值的可证伪失败模式。**G0 GO，G1/G2 NO-GO。**


### 2026-11-20 — S37 内核签发回执/任务哈希验证：原生证明缓存伪造、CAS篡改和任务漂移风险
- [S37 完整实验与原生证据](./experiments/E001/DEV-S37-TASK-BOUND-EVIDENCE.md) · [活动 VM VerifyProbe 门](./crates/organism-seeds/src/s37_evidence_guard.rs) · [受费内核校验](./crates/world-kernel/src/lib.rs) · [7 项原生研究/因果实验](./crates/organism-seeds/tests/s37_evidence_guard.rs) · [**定向 CI #44699875380**](https://github.com/iFrankStudio/OCEE/actions/runs/44699875380) **completed/success，7 passed/0 failed/147.39s**，验收代码 SHA [`0834e07`](https://github.com/iFrankStudio/OCEE/commit/0834e07c49ddd89ddef90aba1961f34291511a97)。全 workspace [#44699875373](https://github.com/iFrankStudio/OCEE/actions/runs/44699875373) 仍须独立验证，不得声称所有回归已过。
- 内核仍只有S36明确授权的单次短输入 Probe，成功时额外内部记录 `ProbeRecord{task_hash:SHA256(public_task_bytes),receipt:exact_issued_TransformExample_bytes}`；新 `WorldCall::VerifyProbe(Bytes)` 由活动 VM 在每次使用本地缓存前真实发起，内核对原始签发记录和**当前任务字节哈希**共同校验，正常/错误一致收费2 A、绝不返回隐藏答案本身；无记录 NotFound、失配 Conflict、证据过长 BadRequest。ProbeRecord 不是 `/self` 可写内容且能随世界 snapshot 重放，严格意义是可信内核 provenance 比对，并非密码学签名。
- P1→P2 0阶段 seed1→55：来源 A14,645、目标 **A25,557/tick255/B24/导入29 A**；1阶段19→73：来源 A24,011、目标 **A25,574/tick255/B24/import32**；2阶段37→91：来源 A34,020、目标 **A25,581/tick255/B24/import35**。同初始 root `40a28629186f555211a745329bab03b1a488c9c581f591dacf9b853d126993d2`，每世界真正 Probe 一次收费52 A、保存证据一次，来源 Verify 两次/目标 Verify一次，正常未见输入第四操作数与 C wire / B FOLD32 均正确。错误旧知识导入后真实 Verify/重学/CAS registry v0→v1 修复 **A26,950/tick269/B24**；Quota用尽时拒绝 **A8,232/tick13/B0**。
- **第一次真实因果伪证据对照**：只用受费 `/self` Write 伪造input `[7,8,9]`→output6，旧 S36 **真实B24**，第四操作数10而正确48；S37 内核无签发记录 Verify NotFound→**B0**。**查询后CAS篡改对照**：成功 Probe 后用同权限付费CAS把缓存值改成10，旧S36第四操作数43而正确48仍B24，S37 第二个候选 Read 时 Validate Conflict→**B0**。**环境真实规则变化对照**：研究者把 v1 的隐藏oracle和公共标签切换为 v2 oracle `2×Len`，旧 S36 输出旧值48而新正确10仍B24，S37 因任务指纹不同 Verify Conflict→**B0**，无法在当前单次预算下自动再次探测，直接尝试返回 Quota且不收费。
- S37 同费可见继承/不可见 registry 对照（P2 seed91）导入各35 A、B均24：**A25,581/tick255 vs A46,057/tick336**，节约20,476 A。旧模块 S28 诊断的新增 `VerifyProbe` 枚举分支已在 [0efbfad](https://github.com/iFrankStudio/OCEE/commit/0efbfad37ecd246f05fa05edd170660ab6ea45c8) 加入，避免此前 S36 新增 Probe 时发生的 E0004 回归。
- **科学边界**：固定54候选和探测策略、内核特权记录与本地模拟 C/B、研究者提供伪造和任务变更事件，不等于自由自修改/真实服务学习；不具备经过验证的密码学证明、并发TOCTOU安全、对任务漂移的自主恢复。此阶段证明限定条件下的缓存证据污染检测与错误任务拒绝。**G0 GO；G1/G2 NO-GO；正式E001尚未预注册。** 下一研究应将任务版本/配额能力与新的合法查询策略关联，在规则改变后可安全重新学习而不无限重试。


### 2026-11-20 — S38：可验证任务升级授权、受费第二次探针、CAS证据更新及真实B能力恢复
- [S38 完整研究与原生因果试验](./experiments/E001/DEV-S38-TASK-VERSION-RELEARNING.md) · [活动VM](./crates/organism-seeds/src/s38_task_recovery.rs) · [内核受费RenewProbe](./crates/world-kernel/src/lib.rs) · [4项原生实验](./crates/organism-seeds/tests/s38_task_recovery.rs) · [**定向CI #44702623338**](https://github.com/iFrankStudio/OCEE/actions/runs/44702623338) **completed/success：4 passed/0 failed/49.40秒**，验收源码 SHA [`2383cf3`](https://github.com/iFrankStudio/OCEE/commit/2383cf30daa2143151e27f9aa0b71fbe618a66f8)。初始root hash `d15bb3aa1985671fe18c881647c3a04e089323a569c00171837df83c390106f2`。
- S37在旧证据与当前任务指纹不同的 VerifyProbe Conflict 时只会B0；S38额外在原活动VM中传递旧真实回执给 `WorldCall::RenewProbe`，内核仅允许严格研究者预置的 `/public/E001/compose-depth` v1→v2、当前公开版本1、尚未续期且旧回执与内核历史记录一致时发放**一次额外许可**（收费7 A）；再通过活动VM的Len/XorFold区别度比较选择新的[7,8,9]第二次受费Probe（52 A），根据v2标签6以真实CAS更新缓存 v0→v1，最终经过额外 VerifyProbe 才允许真实Exec。图静态验证曾拒绝不设限的恢复循环，现通过独立终结验证块**消除无界回路**。同世界最多2次成功Probe、最多1次续期；无合法凭证/不合版本/篡改均禁止额外查询。
- **真正 v1→v2 原地恢复**：P2 seed55在首次成功Probe后由研究环境改变公开任务版本与隐藏oracle为`2×Len`，VM付费Renew7+Probe52，重算未见字节的第四数为**10**，真实B24，最终 **A26,653 /260 ticks**。旧S37对照 **A8,359/B0**，未被免费重置配额。
- **实际P1→P2代码迁移后重新学习**：来源P1 seed1真实学得v1工具hash `ccbec864ef8a002aa15e07a541cfca57200fa8770f51020274f1b1d359aa43c5`（P1 A15,096），导入目标P2 seed55（import29 A）；P2任务变更后重新查询拒绝旧知识，生成新图hash `39c1196f961fc3538686460216d0b0037ed950ec03ac6c5aa5add54addbcf098`，注册表受费CAS v0→v1，真实B24，目标 **A26,945 /267 ticks**。源目标都是真实协议模拟任务而非宿主直接输出答案。
- **伪造、篡改旧证明的拒绝**：不存在内核实际签发时Verify NotFound、不进入续期；真实Probe后再在下一候选READ前以受费CAS污染缓存，Verify Conflict、Renew因旧回执不匹配内核记录返回Conflict且收费7 A，**不授新预算/B0**。直接内核断言：v1续期Denied，v2真旧回执批准一次且收费7 A，第二次Probe耗费52 A返回新标签6，重复续期/第三次Probe均Quota；快照、状态哈希完整重载。
- **工程失败诚实归档**：[首轮 #44702007308](https://github.com/iFrankStudio/OCEE/actions/runs/44702007308) workflow YAML冒号格式错误；[Rust #44702131907](https://github.com/iFrankStudio/OCEE/actions/runs/44702131907) VM验证拒绝unbounded cycle；[改进后 #44702268077](https://github.com/iFrankStudio/OCEE/actions/runs/44702268077) 2/4通过、两项对照测试错误：P1 heldout不能写成固定输入，在途真实Probe响应不能视为被篡改磁盘缓存。修正后 [#44702623338](https://github.com/iFrankStudio/OCEE/actions/runs/44702623338) 4/4成功，没有放宽世界安全验证或替换实验隐藏规则。
- **科学界限**：只对研究者授权的确定性v1→v2单次变更与封闭54候选提供有限恢复，内核有可信旧回执/任务hash，非真实互联网、多任意任务或不受限自主演化。**G0 GO；G1/G2 NO-GO；E001尚未预注册。** 同源码完整 workspace [#44702623319](https://github.com/iFrankStudio/OCEE/actions/runs/44702623319) 仍需独立查看，不以定向通过冒称全量回归。下一步可优先研究多次任务漂移与原子任务版本绑定，减少研究者固定的续期协议，严格限制验证后与真实B之间的TOCTOU。


### 2026-11-20 — S39 原生验证：活动 VM 签发任务版本栅栏，真正 Send 和 C/B 消费处双重防TOCTOU
- [S39 完整记录](./experiments/E001/DEV-S39-REMOTE-TASK-FENCE.md) · [活动VM建栅栏](./crates/organism-seeds/src/s39_task_fenced_remote.rs) · [内核发送/服务消费校验](./crates/world-kernel/src/lib.rs) · [四项原生因果对照](./crates/organism-seeds/tests/s39_task_fence.rs) · [**原生定向 Actions #44704534899**](https://github.com/iFrankStudio/OCEE/actions/runs/44704534899) **completed/success，4 passed /0 failed /104.06秒**，验收源代码 SHA [`2f9a0b7`](https://github.com/iFrankStudio/OCEE/commit/2f9a0b71bddbb559714763790005255f2a15e58b)。同期S38定向回归 [#44704534991](https://github.com/iFrankStudio/OCEE/actions/runs/44704534991) success；同SHA完整 workspace [#44704534900](https://github.com/iFrankStudio/OCEE/actions/runs/44704534900) 仍须独立确认。
- 活动根延续S38主动学习/受费新任务续期和真实第四B数生成，在 `s32_values_saved` 成功后**重新读取本地证据**并向内核 `ArmTaskFence(evidence)`；只有当回执与**内核成功Probe签发记录**及当前公有任务hash完全一致时才付费3 A创建 actor 版本栅栏。`Action::Send`在发送入队前根据该指纹比对当前公开任务，失配Conflict且不扣A/带宽；通过后把待处理消息id绑定同一版本并存入世界state。`process_service_inbox` **在真实C/B服务调用之前再次校验该消息版本**；过期即丢弃并存带id/task_hash的`TaskFenceDrop`，不消耗B gas；正常成功消费或丢弃后清理版本记录，待带宽不足延期时保留。无栅栏旧世界行为保持不变，三类新增状态未启用时省略JSON序列化。
- 冻结初始 root hash `23c42373289b15c801a9b48d5c2599d478d6da447ac9750c0d1d1de8410c651e`；正常P1 seed1→P2 seed55 由真实P1生成程序、目标付费导入 **29 A**、源目标独立主动探测/Arm、专家真实Send与C/B执行，P1 **A15,237**，P2 **A26,150**，双方 **B24**，未发生错误丢弃。正常P2在首次Probe后切换v2，S38途径真正付费Renew7/新Probe52/缓存CAS/图重学，S39Arm新任务哈希后B24，**A26,794 /262 ticks**。
- **真实Send前竞态**：已观测到S39真正Arm Ok后由研究者把任务从v1改到v2（第四U32应由48变10），接下来的实际Send由内核Conflict拒绝，**B0**；无栅栏S38对照B24但计算旧数48，语义错误。
- **真实在途竞态**：两组P2世界实际发送可独立解码的4 U32 REMOTE_EVAL并确认消息**id=26**尚在pending_deliveries；任务此时转v2，S39在C/B处理前发现版本不匹配，`TaskFenceDrop(message_id:26)`记录并B0；无栅栏S38同id服务事件真实消耗B24、第四数48而v2正确10。该区别由原生消息状态/服务事件/B gas审计验证，而不是依赖仅有最终返回值。
- 内核直接验收：假签发凭证Arm NotFound/收费3 A，真实Probe后伪证据Arm Conflict/收费3 A，合法证据Arm Ok且快照一致，任务变化时不能用旧回执重新Arm，直接绕开VM构造Send仍Conflict、不扣A或C带宽、不入队。**安全边界**：本地确定性内核信任成立才支持SEND与消费处原子检查；对Arm前消息、已完成B操作、恶意外部服务、真实网络分布式事务和被拒请求的幂等恢复暂无验证。研究者提供任务/专家/语法和触发时机。**G0 GO；G1/G2 NO-GO；正式E001未预注册。**
- 下一阶段 S40 最有意义的可证伪问题：在受保护消息被丢弃后**何时以及如何安全恢复任务**，既要重新查询并使用新语义，也要证明没有重复B扣费、重放旧消息或凭空成功；应减少对预设重试策略的依赖并考虑服务执行后才失效的不可回滚边界。


### 2026-11-20 — S40：从真实过期消息丢弃到个体自主发起一次恢复、重新学习并正确B只计费一次
- [完整S40研究与失败链](./experiments/E001/DEV-S40-DROPPED-REQUEST-RECOVERY.md) · [P2活动专家检测失败并请求恢复](./crates/organism-seeds/src/s40_dropped_recovery.rs) · [内核TaskFenceDrop/FenceStatus/RestartRoot](./crates/world-kernel/src/lib.rs) · [4项真实跨家族/幂等对照](./crates/organism-seeds/tests/s40_dropped_recovery.rs) · [**定向原生 Actions #44710108675**](https://github.com/iFrankStudio/OCEE/actions/runs/44710108675) **completed/success，4 passed /0 failed /99.83s**，验收代码 commit [6480ac3](https://github.com/iFrankStudio/OCEE/commit/6480ac3f986718d6f41089df74e36e5b882a4507)。同期完整 workspace [#44710108719](https://github.com/iFrankStudio/OCEE/actions/runs/44710108719) **尚未确认最终结果**，不得用4/4冒称全量通过。
- **真实状态链**：P2 world55第一次完整真实RemoteEval message_id26经过S39任务栅栏发送，研究者将环境隐藏oracle/公开任务变v2，C/B消费前确实TaskFenceDrop，旧消息B0。活动P2专家经128轮有界Receive后真实FenceStatus Ok并发出一次RestartRoot，内核仅在丢弃真实、actor相符、当前任务指纹和丢弃observed_hash相同、且从未重启时收8 A，从首次内容寻址root版本重新开始；旧探测历史/旧工具注册不删，清理明确上次工作派生输出/家族分类，然后S38由真实旧回执续期7 A、第二次Probe52 A、缓存v0→v1的CAS、旧图被新v2标签拒绝、工具注册v0→v1的CAS，最终v2正确第四操作数10、新S39栅栏和第二条真实C/B消息。实际只有第二条B气费24，旧请求ID26未消费/未重复B。P2 **A33,213 /883 ticks/B24仅一次**；300后续tick无额外B，活跃程序版本 **0→1→2→3**，冻结root `bf7fba37c48695959ecf0b014fbf81227069222e5f8df463b548dcfcb828b839`。
- **真正来源迁移**：P1 seed1起源主动VM实际生成v1图、B24并消耗 **A15,415**；导入P2 seed55付费 **29 A**，P2旧工作真实发送/丢弃，运行中的专家请求重启，目标独立重新获v2标签/换图/再次发新任务，**A32,110/575 ticks/B24仅一次**，来源与目标完整root字节相同。没有由研究宿主直接替换程序或发送答案。
- **拒绝/正常对照**：没有TaskFenceDrop不能请求恢复；已经恢复一次再次RestartRoot返回Quota；真实丢弃后若任务变回原字节，内核根据当前task hash与drop observed hash不同返回Denied；没有故障正常P2仍B24。老S39受栅栏但无恢复时同样在途丢弃后B0；原S38无栅栏则按既有结果B24但操作数旧值错误，因此不能把S38当作B0负对照。
- **单调CAS重放和派生状态**：S26原路由固定`expected_version=0`，重启后`/self/active`已为v2，因此S40添加只读、受费的 `/sys/active-version`，活动VM读取真实版本后普通CAS切换v2→v3，不复位/绕开安全检查；内核重启仅对本任务硬编码的held-out临时结果、两份远程B工作对象及`/self/discoveries/framing-family`做存储计量恢复，保留工具注册和内核回执以再次核验。原生日志显示不清理framing-family时在重新Arm新栅栏后因该对象创建冲突而无法发送；修订仅补清理清单。
- **工程失败如实保留**：[#44707304132](https://github.com/iFrankStudio/OCEE/actions/runs/44707304132) 与 [#44708193096](https://github.com/iFrankStudio/OCEE/actions/runs/44708193096) 都只有2/4，暴露重复活动CAS/派生数据重用缺陷；[#44709096078](https://github.com/iFrankStudio/OCEE/actions/runs/44709096078) 为诊断用格式化引入Rust E0277编译失败；[#44709246739](https://github.com/iFrankStudio/OCEE/actions/runs/44709246739) 精确证实已复查、重新Probe、CAS重学、Arm成功但Write(/self/discoveries/framing-family)Conflict；[#44709627497](https://github.com/iFrankStudio/OCEE/actions/runs/44709627497) 实现已3/4，最后一项对照误用无栅栏S38并期待B0，改成有栅栏S39后 [#44710108675](https://github.com/iFrankStudio/OCEE/actions/runs/44710108675) 4/4原生成功。没有降低原定B仅一次、未改变隐藏v2规则、未放宽内核安全验证。
- **科学界限**：128轮等待、1次恢复、指定清理清单、已知v1→v2协议、18×3预设程序搜索、两专家、可信单内核C/B服务均研究者预置；能证明这个故障模型里一次因果性的有限自修复与无重复B消费，不能称开放式赛博生命、任意网络服务幂等、无界自主学习或确认性E001。**G0 GO；G1/G2 NO-GO。** 下一阶段重点减少硬编码超时/派生状态白名单，建立受限、可计费的环境失败反馈，并研究多回合因果学习是否真正迁移到未知任务而非只适配研究者已定义的v2语义。

### 2026-11-20 — S40 CI 补充验收（独立查询，不代表新增能力）
- 通过 GitHub Actions jobs API 复查同源码的 [完整 workspace #44710108719](https://github.com/iFrankStudio/OCEE/actions/runs/44710108719)：`kernel` 作业 `completed/cancelled`，因此**全量回归没有通过的证据**；不能把 [S40 定向 #44710108675](https://github.com/iFrankStudio/OCEE/actions/runs/44710108675) 的 `native-dropped-recovery completed/success`（4/4）提升为全 workspace 成功。
- 本次没有修改实验行为、隐藏规则或增添测试，也未重复触发耗时 CI。后续优先检查全量作业取消原因及是否由新提交抢占；如需回归，应只对最新源码进行一次必要的全量运行，不能把 cancelled 视为测试失败或通过。
- 下个可证伪实验优先对 S40 的固定 128 轮等待与硬编码派生状态清理做受费、有限的故障归因；同时保持旧消息 B0、新消息 B24、版本/证据 CAS、快照和负面对照不变量。当前 G0 GO、G1/G2 NO-GO，正式 E001 未启动。


### 2026-11-20 — S41开发性候选，原生运行器未分配；不记为新突破
- [S41完整待验规范及阻断证据](./experiments/E001/DEV-S41-EARLY-DROP-LIFETIME.md) · [受限P2早期故障检测](./crates/organism-seeds/src/s41_early_drop.rs) · [4项预设因果对照](./crates/organism-seeds/tests/s41_early_drop.rs) · [原生工作流](./.github/workflows/s41-early-drop.yml)。S41是在已证实S40一次恢复B24的基础上，尝试把实际消息丢弃到自主RestartRoot之间的检测延迟从等待完128轮有界Receive，改为每次真实 `Receive Empty` 后先付费`FenceStatus`；无滴落继续原有循环，禁止内核自动重启。`FenceStatus`从此前失败不收费，改为**Ok和Empty均收1 A gas**，受既有有限重试上限保护。
- `RestartRoot`由固定5个单一路径的清理升级为固定的生命周期前缀 `/self/results/`、`/self/work/`、`/self/discoveries/`，只清除当前owner属于actor的前回合派生对象，并相应更新storage_used；保留`/self/evidence/`历史证据、`/self/tools/`可复核工具注册、`/self/versions/`不可变程序、`/self/notes/`及其它非匹配前缀。**这种分类仍是研究者给出的策略，不能称个体自行发现因果状态依赖。**S40原monotonic CAS恢复根被抽成可复用函数，不能暗改S40旧实验。
- 已冻结4项待验原生场景：(1) 同seed的S41/S40从真正TaskFenceDrop审计tick到RestartRoot审计tick的延迟，S41至少快40 tick，两个仍B24仅一次；未知名称的结果/工作/发现对象均被清理，独立持久私有对象不被删除；(2) P1真实旧工具跨家族导入P2 v2，新图真实CAS、正确B24；(3) 无drop时受费Empty查询但B正常、无成功恢复；(4) 历史drop但任务hash回滚时仍不得RestartRoot。每场要求世界状态hash与snapshot重载一致。
- **原生 CI 当前被外部运行条件阻断**：[S41 #44748358687](https://github.com/iFrankStudio/OCEE/actions/runs/44748358687) attempt1与单独重试attempt2均`completed/failure`，但job `steps=[]`，`runner_id=0`，运行器根本未分配、没有Rust或测试日志；[同提交 S40 #44748358559](https://github.com/iFrankStudio/OCEE/actions/runs/44748358559)和[全workspace #44748358715](https://github.com/iFrankStudio/OCEE/actions/runs/44748358715)完全相同，不能归因于S41代码，也不能认为S41通过。私人仓库账单配额/组织Actions权限/托管runner供给需由GitHub UI进一步确认。没有可用本地cargo/rustc或外网依赖下载，现阶段不能做原生替代验证。
- 代码静态复核后改为 `key.starts_with(*prefix)` 与 `if_true.as_str()` 以明确Rust借用类型；提交使用`[skip ci]`停止对无效Actions运行器继续产生失败流水。**S41状态=未验/不记突破；G0 GO；G1/G2 NO-GO，E001未预注册。**待runner恢复后手动S41定向→S40回归→必要时workspace，不应所有历史study对每次小修自动运行。下一阶段科学目标转为请求ID绑定的故障证据与因果派生对象淘汰，减少actor级事件和人工目录先验。


### 2026-11-20 — CI预算治理，完整保留可复核性，不绕过S41未验状态
- 新增 [CI-REPLAY-POLICY.md](./CI-REPLAY-POLICY.md) 并将历史 S22–S40 定向工作流的 main push 触发改为手动`workflow_dispatch`，早期S4/S6原本已为手动；保留**当前S41推送定向触发**和**完整workspace在PR上自动检查、main上手动触发**。旧的Cargo执行命令/测试数据和GitHub Actions原生历史完全保留。动机：过去更改同一共享world-kernel/src/lib.rs或organism-seeds/src/lib.rs触发十多个原生作业，浪费私有仓库运行额度且导致早期长任务被自动取消。
- [S41 #44748358687](https://github.com/iFrankStudio/OCEE/actions/runs/44748358687) 两个attempt仍`runner_id=0, steps=[]`；[S40 #44748358559](https://github.com/iFrankStudio/OCEE/actions/runs/44748358559)及[全workspace #44748358715](https://github.com/iFrankStudio/OCEE/actions/runs/44748358715)同样未执行任何步骤。仓库owner需确认Actions预算/账户设置或托管运行器调度情况；没有可用编译/运行时不得谎报任何S41本地/原生成功。治理修改使用`[skip ci]`提交避免继续触发被账户环境阻断的jobs。**S41仍处于工程候选而非科学突破，G0 GO/G1/G2 NO-GO、E001未预注册。**
### 2026-11-20 — S42A：旧drop→最新受保护请求ID 的因果门（待原生验证）
- [S42A开发记录](./experiments/E001/DEV-S42A-REQUEST-CAUSAL-FENCE.md) · [内核实现及反例](./crates/world-kernel/src/lib.rs) · [手动CI](./.github/workflows/s42a-request-fence.yml)。从S40/S41代码静态审查识别 actor 级历史丢弃会误导当前在途请求恢复的风险。新`last_guarded_send` 随成功栅栏 SEND 持久化，`FenceStatus` 和 `RestartRoot` 都必须与最新真实消息ID、当前公开task hash匹配。
- 已提交一项内核负面对照（两条错峰受保护SEND、早丢一条、最新仍在途时拒绝旧drop触发重启；最新也丢弃时才返回可恢复状态），**尚无cargo/rustc及GitHub原生结果**。暂不修改原有S40/S41模型、不假报B计费结果。恢复runner后优先 S42A→S41→S40 定向，必要时workspace；G0 GO，G1/G2 NO-GO，正式E001未预注册。

### 2026-11-21 — S42B：活动P2 VM原生请求ID绑定的工程候选，CI未验
- [研究与因果判据](./experiments/E001/DEV-S42B-VM-REQUEST-RECEIPT.md) · [新活动P2专家](./crates/organism-seeds/src/s42b_request_receipt.rs) · [内核调用/VM ABI](./crates/world-kernel/src/lib.rs) · [单独手动CI](./.github/workflows/s42b-request-receipt.yml)。新`FenceStatusFor/RestartRootFor`接收完整u64请求ID，而非S42A最新请求猜测；VM在实际phase1 REMOTE_EVAL SEND成功后自费保存真实8字节回执，在Empty时读回同ID并用于故障查询/一次恢复。
- 新增**待运行**两个关键测试：大于u32范围的两个受保护在途请求错峰丢弃；真实P2活动VM发送、任务漂移、同ID状态查询及重启、重新学习和B仅结算一次。内核拒绝其他受保护请求仍在途或已有B>0服务事件时恢复（当前单个体E001安全优先、可能牺牲活性）。旧S40/S41个体保持独立、未改其程序图。
- 本轮无法原生运行，不得声称S42B测试成功或E001科学突破；恢复runner后按S42B→S42A→S41/S40→必要时workspace验证。G0 GO，G1/G2 NO-GO，E001仍未预注册。

### 2026-11-21 — S42B 静态代码复核更正，原生验证仍阻断
- 检查新增 `Action` 枚举后旧 S28 诊断的穷举匹配，补上两个新的 ID 绑定分支，避免 Rust E0004 编译失败。修正 S42B VM 回归断言：重启会清理**旧**请求ID，但第二轮正确新 SEND 会重新在工作区保存**新**请求ID；不得错误期待最终工作对象不存在。错峰双SEND单测在第二条刚到达之前不再把其ID误列为伪造负例，防止测试动作自身推动世界tick造成预期错位。
- 这三项均为静态推导的测试/诊断修正，不是 Rust 本地编译或远程 CI 结果。下一步必须以原生执行结果判断 S42B 是否实际实现了 request-id 因果恢复。

### 2026-11-21 — S43A 请求结果状态及已收回复因果认证（工程候选，未原生验证）
- [S43A记录](./experiments/E001/DEV-S43A-REQUEST-OUTCOME-AND-REPLY.md) · [内核与两项最小测试](./crates/world-kernel/src/lib.rs) · [手动定向CI](./.github/workflows/s43a-request-outcome.yml)。新增受费且带实际SEND审计资格验证的 `RequestOutcomeFor`（Unknown/InFlight/Dropped/HandledNoB/CommittedB）以及 `ConfirmResponseFor`（要求真实C→A服务消息和已发生的Receive全文一致），不自动重放、不放宽权限。
- 关键待证伪：合法P2计算即使B20已扣费而回复还在途，也不能视为任务未执行；只有真实Receive后才能认证该回复；正常协议诊断B0不是栅栏丢弃。u64消息ID保留，不等于协议内部u32工作ID。因果验证只在最近4096条审计窗口中寻找所有权/交付证据，过旧证据fail closed。
- **没有cargo/rustc可用，也没有S41–S43A原生成功证据；不声明新生命或E001确认结果。** 先执行S43A窄CI→S42B→S42A→S41/S40，再在有需要时workspace。G0 GO、G1/G2 NO-GO、E001未预注册。

### 2026-11-21 — S43A 静态复核：同协议ID不同消息ID的交叉回复负例
- 在已提交的S43A窄测试中追加**同一项测试内的关键对照**：合法P2 RemoteEval采用相同协议层u32工作ID重复SEND，内核分配不同u64消息ID，服务去重不再次扣B；把第一条实际收到的有效回复用于第二条请求的 `ConfirmResponseFor` 必须Conflict。防止把同一协议工作ID误当全局传输请求身份。将服务事件/栅栏丢弃证据扫描限制为最近4096条，以使单次查询成本有界；过旧状态降级Unknown/Conflict。
- 这仍是待原生验收代码；不得称跨网络 exactly-once、内核/VM单测通过或正式E001结果。验证状态/科学门槛不变。

### 2026-11-21 — S43B 活动VM在解析ACK/RESULT前做真SEND→RECEIVE因果确认（静态候选）
- [研究和反例](./experiments/E001/DEV-S43B-ACTIVE-RECEIPT-CORRELATION.md) · [P2活动个体](./crates/organism-seeds/src/s43b_active_receipts.rs) · [手动窄CI](./.github/workflows/s43b-active-receipts.yml)。每个phase1 ACK / phase2 RESULT候选 SEND 的真实u64回执均由VM写入 `/self/work/s43b-message-<phase><opcode>`，接收后主动读回并调用 `ConfirmResponseFor`，只有服务因果对应的实际Receive消息可进入旧协议解析。
- 不提高128个VM区块上限：新增5个受费确认节点，移除S43B新图中不再可达的4个S40/S41旧式角色级恢复节点；S40/S41/S42B旧图不改。3项**待运行**对照：健康P2 ACK+RESULT，真实任务漂移后新B请求再确认，注入未由服务产生的伪回复则终止而不写结果。任何未验收代码不记科学突破。
- S43B仍受研究者预定phase/工具/可用世界API限制，非通用异步网络主体；本环境无Rust工具链且GitHub runner最近未分配，待runner恢复后S43B→S43A→S42B→S41/S40窄回归。G0 GO、G1/G2 NO-GO，E001仍未校准/预注册。

### 2026-11-21 — S43A.2 同ID不同内容的伪造RECEIVE负例，待原生验证
- 对 S43A/S43B 的源证据依赖做静态安全审查：原先的回复认证缺少服务生成正文 hash，若向A邮箱注入同 response ID、改过正文的假消息再真的 RECEIVE，旧证据链接可误通过。服务事务现在随 `ServiceEvent` 一并存完整C→A Message哈希，`ConfirmResponseFor`要求内容指纹及到期交付，旧快照缺hash则fail-closed。
- 强化原S43A窄测试：向邮箱插入同ID修改正文，确实由Receive交付后认证仍Conflict；随后真服务消息仍可Ok，B费用与快照保持可追溯。此项为**待跑的回归断言**，不宣称已获得结果。

### 2026-11-21 — S43B 独立原生验证触发探针
- 对 S43B P2专家继承路径做静态图构造计数：S21角色压缩后、S22/S23、S31/S32、S40/S41、S42B及S43B共约120个命名区块（含删除4个不可达块后），低于VM的128硬限制；**这是静态推演，非Program.validate或cargo结果**。S43B原生真实图字节大小及运行时间仍需CI。
- 因现有连接不能主动运行workflow_dispatch、容器无cargo且无法访问私有GitHub，启用`s43b-active-receipts.yml`对**工作流自身修改**的单路径main push触发以尝试一次定向原生验证。此规则不会重复启动历史S22–S40，亦不会因S43B普通源码push反复运行。结果必须从实际Actions/job steps确认，不允许按代码已提交推断实验通过。

### 2026-11-21 — S43B 原生runner实际探针返回阻断（非Rust失败）
- [Run #44852637401](https://github.com/iFrankStudio/OCEE/actions/runs/44852637401) 由 `main` 提交 `876e687` 成功触发S43B单项workflow，`completed/failure`，job ID `136687346985`，`steps=[]`，未实际执行 checkout/rust-toolchain/cargo。没有证明S43B编译或VM通过/失败；不能写成科学验收。
- 为免浪费私有仓库Actions预算，已将S43B workflow恢复为仅手动调度。保持S40已验证4/4基线以及S41–S43B待验证闸门，G0 GO G1/G2 NO-GO，正式E001未预注册。应由有管理员权限的仓库/组织所有者检查Actions运行器、账单和策略后再按需手动运行最窄测试。

### 2026-11-21 — 仓库Public后原生Rust验证恢复：S43A 2/2、S43B 3/3、S41 4/4、S42B 1/1
- [S43B通过 Run #44860253323](https://github.com/iFrankStudio/OCEE/actions/runs/44860253323) @ `cf2217b`，3项独立活动VM测试步骤全部成功，覆盖健康 ACK/RESULT 绑定、实际任务漂移重启后新消息关联、无服务来源伪造消息拒绝。
- [S43A通过 Run #44860455869](https://github.com/iFrankStudio/OCEE/actions/runs/44860455869) @ `8805bea`，两项世界内核的执行状态/回复因果及栅栏丢弃与B0服务诊断负对照均通过。
- [S41/S42B混合 Run #44860113013](https://github.com/iFrankStudio/OCEE/actions/runs/44860113013) @ `ba0c664`：S41 4项+S42B 1项实际通过，另3项当时未修正的S43B失败，**整体Run失败**；S43B随后已被独立Run验收。此前 Runner 缺失、`E0716`、VM非法operand和参数类型错误均已留下可溯源失败证据。
- 仓库现为Public，GitHub-hosted Rust job正常运行。已撤销为验证而开启的S43A/S43B自动push触发，回归手动workflow_dispatch。仍需S42A专门回归及必要的workspace确认，不把局部验收声称全仓验收；科学闸门仍G0 GO，G1/G2 NO-GO，正式E001未预注册。

### 2026-11-21 — S42A 原生2/2通过，workspace全量原生测试已启动
- [S42A Run #44861540477](https://github.com/iFrankStudio/OCEE/actions/runs/44861540477) @ `db000dc0`，本次两个原生测试步骤 success，均各1项用例通过。S42A请求栅栏因果/缺失公共任务拒绝获得实际Rust验证。
- [Workspace Run #44861571121](https://github.com/iFrankStudio/OCEE/actions/runs/44861571121) @ `145a3034`，提交时已成功进入Rust `cargo test --workspace -- --show-output` 执行；尚未观测到最终结果，不能声称全仓通过。恢复S42A为手动workflow_dispatch，workspace为手动+PR触发。
- S43A原生2/2与S43B原生3/3的既有证据不变。科学阶段仍G0 GO、G1/G2 NO-GO、E001未校准/预注册。

### 2026-11-21 — S44 状态驱动的安全等待/恢复工程候选
- [设计、负例与界限](./experiments/E001/DEV-S44-CAUSAL-WAIT-AND-RETRY.md) · [活动P2 VM](./crates/organism-seeds/src/s44_outcome_wait.rs) · [原生3项定向CI](./.github/workflows/s44-uncertain-outcome.yml)。基于S43B真实SEND u64回执，Empty后查询S43A的RequestOutcomeFor：InFlight/CommittedB/HandledNoB只等待，Dropped只经核验的RestartRootFor，Unknown fail-closed，不盲目重做已可能消耗B的请求。
- 此为**尚未通过原生CI的研究候选**，不能与 S43A 2/2、S43B 3/3、S42A 2/2 的已验证证据混淆；完整workspace最终结论亦待其独立Run确定。维持G0 GO、G1/G2 NO-GO。

### 2026-11-21 — S44 原生通过3/3；S23全局高延迟负例保留
- [S44 Run #44862964346](https://github.com/iFrankStudio/OCEE/actions/runs/44862964346) @ `fed97e8c` completed/success，三个独立原生Rust用例全过：真实B请求+ACK定向延迟时InFlight/CommittedB均不盲重试、真实栅栏drop才触发一次root重学习、保存u64证据遭破坏时Unknown fail-closed。S44的Program.validate在测试内真实通过。
- [先前失败 #44862804649](https://github.com/iFrankStudio/OCEE/actions/runs/44862804649)：全局6-step网络延迟时虽B24一次、CommitB在途且无错误重启，但旧S23 RESULT操作码扫描耗尽其有界Receive预算，个体最终U32(0)。这是尚未修复的活性局限，不属于S44安全门通过范围。
- [S41回归 #44862672828](https://github.com/iFrankStudio/OCEE/actions/runs/44862672828) @ `b9934ae` 也独立completed/success，但共享lib模块改动不应重复触发昂贵的旧研究。因此S41和S44都改为仅手动workflow_dispatch并用`[skip ci]`封存。
- [完整workspace旧SHA Run #44861571121](https://github.com/iFrankStudio/OCEE/actions/runs/44861571121) 仍按其独立运行记录结论判断；其SHA先于S44，不代表S44全仓集成通过。科学G0 GO、G1/G2 NO-GO，E001未预注册。

### 2026-11-21 — 全量CI终态核验与S44负例边界（无新功能验收）
- 独立读取 [workspace #44861571121](https://github.com/iFrankStudio/OCEE/actions/runs/44861571121) 的运行及jobs记录：旧源码 `145a30348a67e8072a0d1ed09d776f35eeb54e09`，最终 `completed/cancelled`；`kernel` job同为 `completed/cancelled`，其中 `Run world and VM invariant tests` 步骤 `cancelled`，后续S8成本报告/manifest步骤 `skipped`。**这不是测试通过，也不能推断测试断言失败**；不需要为取得“绿色”而重复启动旧SHA全量CI。
- S44 [定向原生3/3 #44862964346](https://github.com/iFrankStudio/OCEE/actions/runs/44862964346) 的成功仅覆盖该workflow所选用例及其源码 `fed97e8cbfccfcb5415d510a71fb2503189c31c6`，不构成完整workspace回归。全局6-step延迟负对照 [#44862804649](https://github.com/iFrankStudio/OCEE/actions/runs/44862804649) 仍为真实红例：B已执行且仅扣24、CommittedB可见，但S23 RESULT操作码扫描在有界等待内未取得结果。后续方案应将**操作码搜索预算**与**已发送请求的在途等待预算**区分，避免把延迟误判为错误opcode；仍须保持同一u64请求ID的真实RECEIVE/服务确认、Unknown不重试、CommittedB不重发、有限A gas及独立低延迟/高延迟/伪回复负对照。这里只是从已有红例推导的待验证假说，**没有新Rust代码或CI验收**。
- 本轮仅完成CI终态审计，不调整G0 GO、G1/G2 NO-GO及E001未校准/未预注册状态。

### 2026-11-21 — 双重有界的Phase2 RESULT等待（S45候选，待原生验证）
- 根据最新 [VM循环作用域静态分析](./experiments/E001/VM-BOUNDED-LOOP-COUNTER-SCOPE.md) 和S44全局6-step真实失败，新增带局部scope和硬全局上限的 `RepeatScoped` VM终结子、继承S44的P2有限相位分派与 [S45定向原生验证](./.github/workflows/s45-scoped-result-wait.yml)。独立单opcode 6次Empty，总896次，上限持久化且不新增重发权限。
- 需以本次原生CI验收VM多scope+Yield+快照、P2全程6-step真实C/B及ACK/RESULT确认、原2-step正常对照。此处尚未有S45通过证据；全量workspace旧运行仍cancelled，G0/G1/G2及E001以实时检查点为准。

### 2026-11-21 — S45从全局6步延迟红例到原生3/3通过（本轮工程实证）
- **[原生 GitHub Actions #44905343381](https://github.com/iFrankStudio/OCEE/actions/runs/44905343381)** @ `e66a691b0c00e8a47ce1f561dc2820c8139905d1`，completed/success：VM `RepeatScoped`双层有限计数+Yield/快照（1/1），S45真实P2**从头到尾延迟6步**ACK/RESULT因果认证和真实B24**仅一次**（1/1，61.51s），原2步对照正确fold32/B24（1/1，31.88s）。S44原全局6步红例是B24而U32(0)；S45固定112候选搜索下将phase2每opcode等待限制6且全部opcode总额896，实得U32(1)并通过真实Request ID确认与快照校验。
- 失败保留：[S45 #44905202275](https://github.com/iFrankStudio/OCEE/actions/runs/44905202275)旧S30诊断未穷尽VM新终结子Rust E0004；[S45 #44905261924](https://github.com/iFrankStudio/OCEE/actions/runs/44905261924)编译成功但错误假设S22 Empty直接走S23，实际S41/S42B已转入phase判定；两者已修复并通过最终窄CI。
- [研究全文](./experiments/E001/DEV-S45-SCOPED-RESULT-LIVENESS.md) · [S45 P2活动程序](./crates/organism-seeds/src/s45_scoped_result_wait.rs) · [VM scoped有界器](./crates/organism-vm/src/lib.rs)。临时工作流push路径恢复仅`workflow_dispatch`。这修复的是封闭确定性C环境的已知高延迟活性问题，不等于多网络条件下无错恢复或开放演化。全仓旧Run #44861571121 cancelled；研究G0 GO、G1/G2 NO-GO；E001未校准/未预注册。

### 2026-11-21 — S45组合故障交叉因果安全实验候选
- [研究协议](./experiments/E001/DEV-S45-COMBINED-FAULTS.md) · [两项原生目标CI](./.github/workflows/s45-concurrent-faults.yml) · [追加的真实活动P2测试](./crates/organism-seeds/tests/s44_uncertain_outcome.rs)。此前 S45 全局高延迟（6步）3/3已过，但未测试真实任务版本漂移与延迟同时发生的恢复，也未在S45的新Phase2等待路径中注入无服务来源伪回复。
- 本轮仅增加两项有明确资源/因果不变量的交叉对照：旧请求真TaskFenceDrop/B0、新请求仅B24一次并真ACK，及RESULT阶段伪回执应ConfirmResponseFor Conflict/无结果成功。**尚未获取本轮原生CI结论**，后续只能按实际Run更新，不能预先记通过；科学闸门不变。

### 2026-11-21 — S45 组合故障真实原生验证2/2完成
- [Actions #44909113918](https://github.com/iFrankStudio/OCEE/actions/runs/44909113918) @ `dc7022ccdfb98120b85b613ba7c4e066fcc5c0dc`，**completed/success，原生2/2 PASS**：全局6步延迟下真实任务漂移触发旧RemoteEval的TaskFenceDrop/B0，活动个体按真实ID付费恢复一次并重新学习，新请求真实B24只执行一次、ACK经过内核确认、最终结果正确（57.90s）；全局6步延迟下Phase2 RESULT已真实发送后注入无服务来源伪消息，虽Receive Ok但ConfirmResponseFor Conflict，无伪成功/B重复/无因重启（51.78s）。逐项真实tick/audit/账本及快照验证。
- [详细研究](./experiments/E001/DEV-S45-COMBINED-FAULTS.md) · [原生两项组合对照](./crates/organism-seeds/tests/s44_uncertain_outcome.rs) · [仅手动重放的CI](./.github/workflows/s45-concurrent-faults.yml)。保留之前S45 3/3原生基线；新证据仅为有限组合故障工程安全，不代表更广泛真实网络或自然开放演化。旧workspace仍取消、科学G0 GO、G1/G2 NO-GO、E001未预注册/校准。

### 2026-11-21 — S45超出已验收延迟窗口的单点探索（待原生结论）
- [研究与解释规则](./experiments/E001/DEV-S45-DELAY-BOUNDARY.md) · [原生单项工作流](./.github/workflows/s45-delay-boundary.yml)。既有S45 delay6成功及组合故障2/2成功均不代表delay8；新增全程delay8真实活动P2探针，打印最终U32结果、B账本、真实u64 SEND ID、VM作用域等待计数及重启记录，强制B<=24、RemoteEval<=1、无无因重启、总预算<=896、成功必须有真实fold32及B24、失败不得写成功结果。**CI尚未运行；测试绿色不自动等于delay8活性成功，必须读取日志的return字段。** 科学G0/G1/G2与E001状态不变。

### 2026-11-21 — S45 全程八步延迟新增原生正例
- [Actions #44911181744](https://github.com/iFrankStudio/OCEE/actions/runs/44911181744) @ `bb924f3bbb46cf4b163204a3992665c679b34d64` **completed/success，单项原生1/1 PASS（43.31s）**。日志明确 `delay=8 return=Some(U32(1)) b=24 remote_ids=[26] result_waits=162 restarts={}`；成功分支验证真实fold32、仅一次B及SEND、快照哈希一致。不同于仅安全测试绿色，本次确实有delay8活性成功证据。此前delay6及组合故障2/2证据保持独立。此固定P2开发seed单点不能外推为通用延迟保证/科学进化。详见[研究记录](./experiments/E001/DEV-S45-DELAY-BOUNDARY.md)。工作流恢复仅手动。旧workspace仍取消，科学G0 GO、G1/G2 NO-GO，E001未校准/预注册。

### 2026-11-21 — S45 新P2协议实例的配对消融（开发集、待原生验证）
- [预定的独立协议种子17/93、全程delay8、S44/S45配对四条轨迹](./experiments/E001/DEV-S45-PAIRED-PROTOCOL-SEED-ABLATION.md) · [真实VM测试](./crates/organism-seeds/tests/s44_uncertain_outcome.rs) · [定向CI](./.github/workflows/s45-protocol-seed-ablation.yml)。此前S45 delay8成功仅在协议seed42，无法直接外推；本试验固定工作任务、世界seed55、预算与服务语义，只改变未暴露给活动个体的协议种子，每组做S44/S45两臂。无论成功与否验收B不重复、真SEND不重发、真实来源确认、成果不伪造及快照；**CI绿色不等于四臂活性都成功，必须读取四行S45_PAIRED_ABLATION**。此条为提交前实验设计，尚未原生验证。

### 2026-11-21 — 冻结的P2协议种子配对消融：安全通过，任务0/4失败
- [真正原生Run #44916855269](https://github.com/iFrankStudio/OCEE/actions/runs/44916855269) @ `519f9ccb20d389400490eb6accee61b82397d1b9`，completed/success仅表示本轮预设的4条安全路径断言通过；seed17/93 × S44/S45旧图四臂实际都返回U32(0)、B0、没有真实REMOTE_EVAL；共享s23_receive_retry=128，s45_result_retry=0、step411，表明未到Phase2就耗尽Phase0等候预算。原生[实验记录及完整失败表](./experiments/E001/DEV-S45-PAIRED-PROTOCOL-SEED-ABLATION.md)。**绝不把安全绿色误报成活性成功。**
- 新设工程回归：仍固定协议seed17/93和全程delay8，只在S45 Phase0增加独立每opcode与总额双限等待；Phase1的真实request outcome/restart与Phase2安全确认不放宽，之后单独验收两种协议中的真B24一次、真实ACK/RESULT及快照。原旧配对运行SHA和阴性结论永久保留。本段新修复**尚未获得CI通过证据**。

### 2026-11-21 — S45 Phase0 REMOTE_EVAL探索修复，冻结失败样本回归2/2成功
- [既有配对阴性 #44916855269](https://github.com/iFrankStudio/OCEE/actions/runs/44916855269) @ `519f9ccb` 四臂安全通过但活性0/4（seed17/93每组S44、旧S45均B0，旧S23共享128预算提前耗尽），已不可逆归档。
- [**原生修复Run #44917248521**](https://github.com/iFrankStudio/OCEE/actions/runs/44917248521) @ `4cbf8743b63eff8de55ae1d8bdd3b872f9e11d8e`，**completed/success，1项Rust测试、内部两完整活动P2轨迹2/2真成功（407.03s）**：seed17全程delay8结果U32(1)、真实B24一次、真实RemoteEval ID120，Phase0/Phase2分别354/312次scoped wait、tick2140；seed93同为U32(1)/B24一次、ID108、阶段等待318/360、tick2198。均具真正ACK与RESULT `ConfirmResponseFor` 通过、结果fold32正确、无无因Root重启、快照一致。
- 新S45 Phase0 REMOTE_EVAL opcode探索和Phase2 RESULT各采用**单候选6、每阶段总896**的局部+全局双限；Phase1受限真实ID恢复及Phase3不变。修复前失败样本和成功后的目标相同，属**开发集定向修复**而非新独立确认集；先前42协议seed既有基线不等于当前修订SHA全回归。旧workspace取消，不得说全仓通过；G0 GO、G1/G2 NO-GO，E001未校准/未预注册。
- [完整负/正因果证据及研究限制](./experiments/E001/DEV-S45-PAIRED-PROTOCOL-SEED-ABLATION.md)。两次临时workflow push触发恢复仅手动，以免历史实验自动反复运行。

### 2026-11-22 — 执行前冻结的四P2协议实例保留集：原生运行候选
- 自动研究 [预先冻结的保留集协议](./experiments/E001/DEV-P2-FROZEN-HOLDOUT-PROTOCOL.md) 定义全程 delay8 / P2 protocol seed **311, 587, 941, 2027**，被测活动P2代码为 S45 Phase0+Phase2 已验证版 `4cbf8743`（当前 `main` 无该程序的语义更改）。本次只添加 [一项被显式忽略的原生保留集测试](./crates/organism-seeds/tests/s44_uncertain_outcome.rs) 及 [四种子定向矩阵CI](./.github/workflows/p2-frozen-holdout.yml)，不改变个体程序、协议、世界或资源。每实例独立运行原14k tick夹具、持续delay8、日志输出实际成功/B/ACK/RESULT/等待/VM gas及真实opcode作用域边界；失败仍纳入分母4。
- 初始状态：**仅代码已提交，CI及保留集活性未验收**；测试绿仅意味无B双扣/盲重试、所有明确安全断言成立，不等于四条均成功。与正式E001预注册无关，G0 GO、G1/G2 NO-GO。

### 2026-11-22 — 执行前冻结的4个 P2 开发保留实例原生 4/4 成功
- [唯一首次原生 Run #44983342484](https://github.com/iFrankStudio/OCEE/actions/runs/44983342484) @ `a8c812a0f59ca5477e00c36080c2019e2fddbbf7`，**completed/success，四个隔离的Rust matrix jobs全部通过**，真实任务 `U32(1)`、独立fold32、B24一次、真正C-SEND/ACK与RESULT的u64 ID认证、快照及双层界限均通过。预先冻结协议seed 311/587/941/2027，全部在原本固定 `message_delay=8` 下执行，且被测P2程序哈希四组一致 `0f9163bdff40a2ac5cbee63586353ea394f639d6dc7cc190ac34c811634c518e`。
- 四组的Phase0/Phase2等待分别300/366、612/294、348/342、348/6；VM gas分别75,721、94,248、76,969、36,466；A动作gas分别11,552、11,925、11,554、10,156；完成tick分别2167、2811、2223、1103。成功为**4/4预固定开发保留实例**，不是正式E001确认性集/真正未知语法自主发现。原研究夹具 `a_gas_per_epoch=100000` 明显高于E001初始12000、后4000的资源门槛，仍没有A/B/C/D对照或净成本优势证据；G0 GO、G1/G2 NO-GO，E001未校准/未预注册。完整逐实例原生记录见[保留集报告](./experiments/E001/DEV-P2-FROZEN-HOLDOUT-PROTOCOL.md)，工作流恢复仅手动。

### 2026-11-22 — P2 富裕资源成功后，开始E001式A gas压力校准（未验收）
- [预先固定的资源校准协议](./experiments/E001/DEV-P2-A-GAS-PRESSURE.md) 与 [两seed 2027/587 原生定向工作流](./.github/workflows/p2-resource-pressure.yml)。此前[保留集4/4](https://github.com/iFrankStudio/OCEE/actions/runs/44983342484)使用高达A 100000 gas/epoch的装载与运行夹具，不能替代E001初始12000、8192步下调4000/epoch的验证。新测试保持原S45协议/世界语义不变，明确将研究者已计费装载记为**特权free-genesis反事实**，运行前重置A账户12000、计划真实资源变更事件。选两组已见开发seed（省资源2027、高成本587），最大原14000个自主tick，区分任务成功、失败和未完成删失；完整账本与真实B24/ACK/RESULT判据不放宽。**待原生CI日志，不得提前记通过或失败**。

### 2026-11-22 — 补充收费基因组初始条件验证（seed2027，待原生验收）
- 前述免费装载压力试验已显示seed2027在12000 A gas/epoch的初始资源下活动运行成功，初始基因组装载曾实际消耗8818 A gas但由实验夹具重置余额；现追加[真实收费genesis对照](./experiments/E001/DEV-P2-A-GAS-PRESSURE.md)与[独立定向CI](./.github/workflows/p2-charged-genesis.yml)，强制先用12000真实额度写四次研究者提供的程序并验算余额，再保留余量让个体活动且不特权补偿，8192步按E001要求降4000。seed仍为已公开2027，非新独立保留样本；不改变S45活动程序及其hash。**候选待CI验证，不预报活性结论。**

### 2026-11-22 — A 12k→4k真实epoch资源压力：原生2/2成功（带free-genesis重要限制）
- [Run #44987651536](https://github.com/iFrankStudio/OCEE/actions/runs/44987651536) @ `2452464e299b1c39192ef911a47e3a4dcd3cf7c3` completed/success，2独立原生jobs：协议seed2027在每epoch 12000下第3103步真`U32(1)`/B24一次、VM35934+A操作1318、Gas拒绝2022次；seed587第8217步真`U32(1)`/B24一次、VM94045+A操作3097、Gas拒绝5419次，正规资源事件已在8192将其A额度降为4000/epoch。均通过真实u64 ID ACK/RESULT确认、fold32及快照校验，无盲重试/未授权重启。
- **此两实例预置基因组由研究者在100000 gas配置下写入花费8818，然后强制把账户补回12000**；这是一种有利的free-genesis反事实，不能报告成完整E001资源符合。单独的实际12k计费基因组对照（seed2027）仍需读取本独立[charged-genesis workflow](./.github/workflows/p2-charged-genesis.yml)结论。此阶段没有证明4000/epoch下长期自治、工具原创或本地基线净收益。完整记录见[资源压力报告](./experiments/E001/DEV-P2-A-GAS-PRESSURE.md)。研究门槛G0 GO、G1/G2 NO-GO，E001未预注册/校准。

### 2026-11-22 — 初始12000 A gas真正计费的P2启动与任务原生成功
- [Run #44988134196](https://github.com/iFrankStudio/OCEE/actions/runs/44988134196) @ `2c50ac7490370f30571d44997e8f28fed052731d` completed/success，原生1/1：协议seed2027，4次初始genome Write在真实首epoch12000额度内扣8818（初始余3182，无特权补满），后续VM36310+A动作1329、Gas拒绝2266次，**step3351真U32(1)和B24只一次**，ACK/RESULT实际u64 ID118/120内核认证、fold32与快照一致，无无因重启。合计总A gas46457，跨epoch正常补充。
- 收费启动实例早于8192结束，故尚未直接验证“收费启动 + 4000额度降额”同时成立；另一个free-genesis seed587确实降额后完成，须严格分开。无自主生成协议/净资源优势证据。 [协议与原生账本](./experiments/E001/DEV-P2-A-GAS-PRESSURE.md)，定向CI仅手动，科学G0 GO、G1/G2 NO-GO。

### 2026-11-22 — P2收费genesis+真实4k降额组合，固定高成本seed587（待原生验证）
- 已核对实时main `9e811559949d28c96897147bbec9bca713acfe4a` 和最新Actions，没有新的手动/自动研究覆盖旧证据。此前[free-genesis下的587降额正例](https://github.com/iFrankStudio/OCEE/actions/runs/44987651536)与[2027收费genesis正例](https://github.com/iFrankStudio/OCEE/actions/runs/44988134196)分别通过，不能合并推断同一活动轨迹成功。新增[单一轨迹组合实验协议](./experiments/E001/DEV-P2-CHARGED-GENESIS-DOWNSHIFT.md)及[只针对一项原生CI](./.github/workflows/p2-charged-genesis-downshift.yml)，固定已见开发P2 seed587、消息delay8、初始A12000真实Write扣费且不补余额、step8192降至4000；额外要求降额后**实际VM gas扣费>0**、最终任务U32(1)、真实ACK+RESULT认证及B24一次。原有专用活动程序未更改；观察期不延长。**待真正原生CI结果，不预报成功**；科学G0 GO、G1/G2 NO-GO，E001未预注册/校准。

### 2026-11-22 — P2收费genesis与真实A降额4k同轨迹原生验收成功
- [GitHub Actions #44989858138](https://github.com/iFrankStudio/OCEE/actions/runs/44989858138) @ `11f5845cb7f76ff3b43e7f7b31248a24e61291d0`，**completed/success；Rust单项1/1 PASS（564.36s）**。固定已见开发seed587/P2延迟8，研究者提供S45初始程序在真实A12000额度内四次Write支付8818、首次活动余额3182，未补回；step8192正规降至4000，降额后仍产生**267个有效VM tick、真实VM gas9911**；在step10303个体真U32(1)/B24只一次，RemoteEval u64 ID206，ACK和RESULT真正因果确认、fold32和快照一致，Gas拒绝7500，Invalid/Denied为0。活动A VM94229+world动作3105，加启动8818后真实总A**106152 gas**，原S45活动程序hash未变化。此前free-genesis seed587成功step8217，两实验严格保留不同初始化条件；这次补齐此前无法合并的单条组合轨迹。
- [原生研究报告与明确局限](./experiments/E001/DEV-P2-CHARGED-GENESIS-DOWNSHIFT.md)。仅证实固定研究者专用程序在分epoch紧资源中有状态继续执行并完成一次真实任务；**不证明**个体自行优化A资源、创造协议适配器、跨家族演化或远程任务净成本优势；G0 GO、G1/G2 NO-GO，E001未校准/正式预注册。完成的一次性workflow恢复仅手动。

### 2026-11-22 — 同一真实四U32操作数的A本地/远程计算边际成本对照（待原生CI）
- 实时main `9632f8dbdc2d89d0ccb007f78e5e0d3de878404e` 已复核，无新自动提交。上一轮已证明seed587收费genesis及4k降额能完成；**远程计算是否节省A资源仍缺证据**。启动[研究协议](./experiments/E001/DEV-P2-MATCHED-LOCAL-FOLD-COST.md)及[唯一原生目标CI](./.github/workflows/p2-matched-local-fold-counterfactual.yml)：固定已见开发P2 seed2027，收费12000 A启动，原S45先自行生成16字节真实REMOTE_VALUES并成功B24/因果认证，之后仅由外部研究夹具从真实完成快照分叉，使用研究者额外编制的通用纯VM本地FOLD32，原样接收同一16字节，原生真实A注册/EXEC扣费、对比逐项真实A/B和C通信成本。本地纯实现使用ByteAt/Add/Div及绕转/溢出控制，禁止宿主提前提供结果，不能算个体自行发现本地算法或完整同起点A-only对照。**现仅代码和实验设计提交，未取得新CI结论，G0 GO、G1/G2 NO-GO**。

### 2026-11-22 — 首次原生同一真实操作数A本地FOLD32边际成本反事实通过
- 原始[Run #44991946675](https://github.com/iFrankStudio/OCEE/actions/runs/44991946675) @ `000ad9a`因测试误取ActionResult.result.gas_charged而编译E0609失败，未运行；仅修正4处字段访问。修复[**原生Run #44992095414**](https://github.com/iFrankStudio/OCEE/actions/runs/44992095414) @ `718c710ac55c5afbc48a2f96cd4ab7a5f3f9d36b` **completed/success，1/1 Rust测试（264.37s）**，原S45收费genesis开发seed2027真实完成任务step3351、B24一次、真正ACK/RESULT请求ID认证，原A总gas**46457**（VM36310+动作10147，含genesis8818）、发往C真实成功SEND**61次**、A→C计费带宽**1726**。从原world快照分支，由研究者另写的**通用纯VM本地FOLD32**真实扣A安装**346**、对原root实际生成的同四个LE U32执行仅**165**，合计**511 A gas**；结果都为`1415179467`，与B及独立fold32一致，原世界/个体决策不变、无第二次B。
- 这是首次真正量化**已知四个U32时末端本地FOLD32便宜**；不是同起点等任务对照，不能直接将46457/511相减称远端净亏损：远端路径还承担公共任务学习、工具验证与未知第四操作数生成，本地算法由研究者预制且只在事后得到实际操作数。**尚无远程执行对A的净节约证据，必须开展A-only与A+B完整等资源配对基线及长期复用控制**。详见[实验原生账本与局限](./experiments/E001/DEV-P2-MATCHED-LOCAL-FOLD-COST.md)，旧workspace CI取消状态不变，科学G0 GO、G1/G2 NO-GO，E001未校准/正式预注册。定向工作流恢复只手动。

### 2026-11-22 — 原始快照同起点完整任务A-only/A+B配对（开发集，待原生验证）
- 已复核main `54db435fc98bbb9202814a3e96de4a5d0ce6952e` 与最新原生记录。此前同真实U32末端反事实不具完整任务等起点。新增[执行前固定的配对方案](./experiments/E001/DEV-P2-EQUAL-ORIGIN-LOCAL-REMOTE-PAIR.md)和[只跑两臂的原生CI](./.github/workflows/p2-equal-origin-route-pair.yml)：固定已见P2 seed2027，12k gas/epoch收费装载P1、原S45 P2、完全相同根程序及本地FOLD32，分叉前hash完全一致；两臂只由**研究者**等额Write一字节L/R。共同root完成原公共学习、probe、第四操作数后，选择真实本地VM Exec与付费Write，或原S45真实远程B24+ACK/RESULT，严格对齐任务、观察/资源/初始能力；各记录A/B/C gas和完成/失败分母。**路由是研究者预设，不是自主资源优化；CI未验收，不能声称成果**。

### 2026-11-22 — 同起点路由配对首轮L失败与后置有界gas重试（开发修复）
- [首轮Run #44994405005](https://github.com/iFrankStudio/OCEE/actions/runs/44994405005) @ `bb401d1a989802fb9579b01f9ddb292882909aa2` 的L臂真U32(0)失败于step1025，B0/C-SEND0/无成功本地Exec、gas拒绝981；R当时仍运行，严禁报完整任务2/2。初步诊断是隔离Exec在低可用A余额下返回Gas，原本root分支非Ok即失败，区别于连续VM的跨epoch进度保存；现开发后置修复仅允许本地Exec遇真Gas时经`RepeatBounded limit2048`重新Read输入并付费重试，其他非Ok仍fail-closed，不增加A额度/改变seed/路由/算法工具；追加实际Exec-Gas日志用于验证机制。**这不是重新预注册，需重新原生验证两臂。** 详见[完整研究记录](./experiments/E001/DEV-P2-EQUAL-ORIGIN-LOCAL-REMOTE-PAIR.md)。

### 2026-11-22 — 等起点A-only/A+B原生首次1/2，L失败保留，修复版待CI
- [Run #44994405005](https://github.com/iFrankStudio/OCEE/actions/runs/44994405005) @ `bb401d1a` 已完成：**R=U32(1)真成功**，A47350/B24/C-SEND61/step3383；**L=U32(0)失败**，A12015/B0/C0/step1025、无成功local Exec。两臂初始world state hash和共同root/初始化费用完全一致；无法把L未完成成本当成功。已独立提交`2bd9fc9`仅真Exec Gas有界重试修复，新一轮两臂完整复测尚未验证；必须保留首次红例。

### 2026-11-22 — 更正L失败根因：原root的P1切换被误截获；撤回无证据gas重试
- [二次 CI #44994931874](https://github.com/iFrankStudio/OCEE/actions/runs/44994931874) @ `9d9afdc8` 两臂均在启动前`InvalidProgram("repeat limit exceeds 256")`，无完整任务执行，原红例保留。进一步读源码发现`switch_active`最初用于P1学习路由，原研究者`L`在操作数还未产生时截获P1，直接Read缺失对象而导致U32(0)。先前将L失败猜测为isolated Exec缺gas**缺乏依据**，现从开发图中撤销后置非法/未经证实的有界Gas重试。修复后只在switch目标hash**确为S45 P2**时接受本地或远端选择，P1切换完全原样，仍为相同收费genesis/程序内容hash两臂、同任务同资源；待第三版原生配对验证。完整负例及纠偏见[实验记录](./experiments/E001/DEV-P2-EQUAL-ORIGIN-LOCAL-REMOTE-PAIR.md)。

### 2026-11-22 — 首次等起点完整任务本地/远程配对2/2真成功：远程多花35123 A gas
- [第三版原生CI Run #44995228916](https://github.com/iFrankStudio/OCEE/actions/runs/44995228916) @ `46a47f91f76d738c9cfbc69bcd93d5aa54b84bcc`，**completed/success，2个隔离原生Rust jobs均通过**。两臂同一初始world `state_hash=85e36d4f8db82e7b2c4ebf829a93bcdd3d3390441ca6012a21e47e969fe1ed23`，同一活动root hash `94fbac40626e577c63e7dc310cd0ea57be1468d9259d95b359017c7b4307d840`、共同真实genesis**9462 A gas**（余额2538）、route设置均3 A gas。同seed2027/全程delay8/12kA分epoch/相同真实任务与工具，研究者L/R一字节路由只在真正P2 handover起作用；此前错误地截获P1导致L失败，现保留首次[1/2红例 #44994405005](https://github.com/iFrankStudio/OCEE/actions/runs/44994405005)及VM循环limit错误[0/2红例 #44994931874](https://github.com/iFrankStudio/OCEE/actions/runs/44994931874)，不写成原次成功。
- **L本地**：完整任务真U32(1)、独立fold32 **1415179467**、B0/C-SEND0、单次付费本地纯VM Exec165、总A**12236**（VM2368+动作9868）、Gas拒绝981、step1027；**R远程**：同真实结果及真B24一次，RemoteEval ID118与ACK/RESULT真实确认，C-SEND61/带宽1726，总A**47359**（VM36555+动作10804）、Gas拒绝2279、step3383。双方快照正确、无非法VM/错误Root重启。**同起点真实资源净差`R-L=35123 A gas`，远程另耗B/通信且多2356步**；此开发任务远程路径不具A gas净优势。
- **重要限制**：L/R由研究者控制路由，公有P2完整专家和本地FOLD32均由研究者预装且两臂等额付费，不是个体自行比较工具或原生演化；尚未建立正式E001 A/B/C/D机制、跨任务/跨家族与长生命周期可继承结果。完整[方案、三次原生运行、负例与成本账本](./experiments/E001/DEV-P2-EQUAL-ORIGIN-LOCAL-REMOTE-PAIR.md)；本实验workflow恢复仅手动。科学G0 GO、G1/G2 NO-GO。

### 2026-11-22 — 实际本地EXEC反馈选择本地/远端路径（开发候选，待原生证据）
- [实验冻结协议](./experiments/E001/DEV-P2-FEEDBACK-AVAILABILITY-ROUTE.md) · [独立原生两臂工作流](./.github/workflows/p2-feedback-route.yml) · [活动VM路由根与测试](./crates/organism-seeds/tests/s44_uncertain_outcome.rs)。前一等起点实测本地12236 A、远程47359 A的负收益已封存；它的单字节路由仍是研究者指定。本次撤销同源根的研究者L/R读取，在真实P2 handover后由同一VM先付费尝试本地Exec，返回Ok则直接保存正确本地FOLD32；仅真实NotFound才切换已有P2专家、付费完成B24及双请求因果确认，Gas/其它错误不盲切。两个不同初始能力条件PRESENT/ABSENT分开审计，**不误称同起点成本净对照**；S45协议/资源和任务保持开发seed2027/延迟8/12000 A/14k tick。
- 新工作流仅对其自身文件的这次push安排一次定向matrix；**当前尚无原生CI结果，不宣称成功、更不宣称已学会净收益最优策略**。存在明显后续反例：本地工具存在但返回错误值时，单凭Exec Ok不能判断语义正确。科学G0 GO、G1/G2 NO-GO；E001未预注册。
- [首次原生 #44997491803](https://github.com/iFrankStudio/OCEE/actions/runs/44997491803) @ 84c3f7f：ABSENT 原生 1/1 真成功，Exec NotFound=1、B24一次、真正u64 ACK/RESULT认证、结果1415179467、A47017、step3366；PRESENT 同源码原生 0/1，step1025 提前U32(0)、没有本地Exec、B0、A12033；整体Run为红色，不能记整项通过。两臂初始能力不同，不能做同起点成本差解释。先对PRESENT追加只在失败时打印末段真实审计（不改变VM、样本、预算），单独调试，不预设是缺Gas还是阶段早切；后续两臂必须一起复验。
- [PRESENT诊断 Run #44998024761](https://github.com/iFrankStudio/OCEE/actions/runs/44998024761) @ 9cef866 真实失败：step40 Read工作输入成功；step41 实际本地Exec扣85 A gas后Code::Gas，因活动root未区分临时Gas与真正NotFound而回到failed，长达约983个无A额度tick后step1024 U32(0)结束。不能说完全没有尝试Exec。本次只新增8次硬上限的付费Gas-only本地重试路径；NotFound唯一触发B回退，不提高A gas额度、tick上限或改变已有种子。两臂已恢复在同一新源码下的独立完整CI矩阵，结果待验证；首次红例永久保存。科学G0 GO、G1/G2 NO-GO，E001未预注册。

### 2026-11-22 — 真实 Exec 反馈路由最终 2/2 原生通过，失败链保留
- [最终原生 Run #44998219987](https://github.com/iFrankStudio/OCEE/actions/runs/44998219987) @ afcfa56b37d8950629ac9e7617a4855ecef5bae9，completed/success，PRESENT/ABSENT 独立Rust各1/1通过。相同活动根 d1de40feea835290be333152058b2de07193f0fb0844e47b6869cf7604e1e7db 无人工L/R读路由，而在P2 handover后按真实本地Exec反馈作选择：PRESENT 真正本地 Exec Ok1次、A12318、B0/C0、step1028；ABSENT 真正 Exec NotFound1次才转远端、A47055、B24一次、C SEND61、step3368，RemoteEval ID118与真实Result ID120由ConfirmResponseFor确认。两条件均U32(1)、实际结果1415179467，独立fold32及世界快照一致。
- 首次两臂 Run #44997491803 中PRESENT失败，后续 [诊断 #44997843628](https://github.com/iFrankStudio/OCEE/actions/runs/44997843628) 和 [精准动作诊断 #44998024761](https://github.com/iFrankStudio/OCEE/actions/runs/44998024761) 均红色，揭示step41真实Exec扣85 A gas后Code::Gas，旧根误当硬故障；后置只增加8次RepeatBounded的Gas-only重新Read+Exec，真实NotFound仍是唯一远端回退，其他错误fail-closed。无额度补偿、无更换样本或延长窗口。完整研究见[实验报告](./experiments/E001/DEV-P2-FEEDBACK-AVAILABILITY-ROUTE.md)；专用workflow已设为仅手动。
- 两条件的初始本地工具可用性与genesis A真实费率不同，**不构成同起点净成本对照**；能力边界仅为研究者写定的条件策略在活动VM中依据真实付费反馈执行，而非成本学习、原创算法或开放式演化。G0 GO，G1/G2 NO-GO，正式E001仍未校准/预注册。

### 2026-11-22 — 真正语义Ok假成功三臂原生3/3：验证了可执行并不等于正确
- [原生 Run #45002443707](https://github.com/iFrankStudio/OCEE/actions/runs/45002443707) @ 8fb5f1b297498224dc6439912f8f3a36ffcd7412，completed/success，VALID/ABSENT/CORRUPT 三独立原生Rust jobs 3/3通过，且三者相同真实活动root hash 6bdcf2bd416d52f7e922d8de383dbd63b31de9eda7e30aa5d9d499435714410d，种子2027/delay8/12000 A gas/epoch/14k ticks不变。VALID 真 Exec Ok=1415179467、真实写入正确值并U32(1)、总A12286、B0/C0、step1027；ABSENT 真 Exec NotFound=1并真实远程B24一次、C SEND61、确认RemoteEval u64 ID118及Result ID120、总A47025、step3368且正确；**CORRUPT 的合法收费纯VM在同一真实四U32输入返回Exec Ok=1415179468，但独立真值1415179467，活动根仍写入错误值并返回U32(1)**，总A12291、B0/C0、step1027。三臂均无非法越权/无因恢复，snapshot一致。**绿灯证明负反例存在，绝不代表个体已修复语义错误**。
- [实验冻结、原始程序与结果](./experiments/E001/DEV-P2-SEMANTIC-OK-COUNTEREXAMPLE.md)；该反例只表明研究者预置的可用性回退缺少自有独立语义证据，不自动意味着开放式学习失败，也不能以不同初始能力3臂推断等起点净效用。下一闸门必须以实际、合法、计费的独立证据建立拒绝假成功的机制，验证冲突时不保存且不盲切B；所有正确参考值只在研究者测试端出现，不可由VM特权读取。一次性定向CI恢复仅手动，G0 GO、G1/G2 NO-GO、E001未预注册。

### 2026-11-22 — 双纯VM工具付费语义冲突原生4/4通过：能拒绝分歧但仍无法识别共错
- [GitHub Actions #45019867266](https://github.com/iFrankStudio/OCEE/actions/runs/45019867266) @ 00d69284ef427397476edeb54c34e75901631640，completed/success，四个独立原生Rust jobs AGREE_VALID/DISAGREE/AGREE_WRONG/UNKNOWN 4/4。四臂真正相同活动根hash 2a4f5080f1fffc38452889cdc413466b61421829fbd33f9fd85134e215de1f14；根自行经付费Read读两个研究者注册的程序hash、对自行产生的同16字节输入分别真Exec、在内部比对收到的payload。AGREE_VALID 两次Exec Ok=1415179467且正确落盘U32(1)，总A13446、B0/C0；**DISAGREE** 两次Exec Ok=1415179467与1415179468，根返回U32(0)、无成功落盘，总A13405，确证**实际冲突拒绝**；**AGREE_WRONG** 两个不同合法程序均真Exec Ok=1415179468，独立正确值1415179467，根仍保存错误值并U32(1)、总A13458，确证**两份一致不能证明正确**；**UNKNOWN** 首次Exec Ok=1415179467、第二次真NotFound，返回U32(0)、无落盘、总A12525。四臂均真实genesis收费、无B/C、快照一致、无非法重启；UNKNOWN不计入双Exec Ok分母。不同候选安装与genesis成本不能作等起点净资源因果对照。
- [完整冻结协议、四臂原生证据与局限](./experiments/E001/DEV-P2-METERED-DISAGREEMENT-PROTOCOL.md)；一次性CI恢复workflow_dispatch仅手动。这里仅有研究者预设的有界冲突检测机制，未获得独立的语义真值、学习路径选择或原生演化证据。下一门槛为合法、付费、非共同错误来源的任务证据，及不一致/不确定时的保守处理。G0 GO，G1/G2 NO-GO，正式E001仍未校准预注册。

### 2026-11-22 — 收费零输入任务见证：能识别恒定共错但漏掉零点保真的共错；原生4/4
- [第一次#45039624800](https://github.com/iFrankStudio/OCEE/actions/runs/45039624800) @7149890首次四臂均因 Program.validate("block count") 在世界任务之前0/4失败。严格MAX_BLOCKS=128不动，仅从root entry遍历保留各种明确控制流边上的可达块（旧P2路径不可达图裁除），二次[真实Run #45039761198](https://github.com/iFrankStudio/OCEE/actions/runs/45039761198) @4bfa7d2 completed/success，4个独立jobs 4/4。四臂root共同hash 2245a5d2a9bce52ab64ad4219e3803f8f98f17ccddc5a40172356cad829a6a84；世界seed55、P2 seed2027、delay8、A12000/epoch收费genesis、14k自主tick上限不变，非原生oracle。
- VALID 真任务Exec两次1415179467、主工具第三次有偿零输入Exec=0（165 gas），正确写入结果、U32(1)、总A13675；COMMON_PLUS_ONE真任务双Exec都1415179468、额外零输入Exec真返回1（167gas）与根内公开FOLD32零约束冲突，返回U32(0)、**没有结果落盘**、总A13640；**COMMON_DOUBLE**双不同程序真Exec都2830358934且全零Exec真=0（166gas），根依然落盘这个错误值并U32(1)，总A13684，证明单零约束无法保证全部输入正确；DISAGREE原任务两Exec分别1415179467和1415179468，根直接返回U32(0)，没有额外零输入Exec、无落盘、总A13380。四臂B0/C-SEND0、无非法重启、snapshot一致，独立真实fold32=1415179467只在测试审计出现。
- [完整预冻结协议及包括首次失败的原生账本](./experiments/E001/DEV-P2-METERED-ZERO-ANCHOR-WITNESS.md)；零规则由研究者预设、工具也由研究者安装，这是有界任务见证不是自主发现/学习或一般正确性证明。不同初始安装计费不可作等起点资源净收益因果结论，下一阶段需更强独立任务可验证证据及跨任务应对共错；独立CI恢复为workflow_dispatch仅手动。G0 GO，G1/G2 NO-GO，正式E001未校准预注册。

### 2026-11-23 — P2付费任务变形见证最终4/4真成功，同时保留共享错误可绕过反例
- 新[执行前冻结的变形验证协议及完整红绿账本](./experiments/E001/DEV-P2-METERED-METAMORPHIC-CHECK.md)：活动VM先真Exec两套独立实现的工具、比较实际四U32同任务结果，再真Exec已知全零见证；全部都通过时由根付费Read自己实际生成的16字节工作输入、以通用ReplaceByte/Xor翻转byte0最低位并付费Exec主工具，利用公开FOLD32任务关系 `F(x0 xor 1,x1,x2,x3) = F(x) ± 1` 验证任务具体输出变化，宿主正确值仅用于外部断言。根与工具由研究者预设，非自主学会验证。
- 首次[原生#45099227328](https://github.com/iFrankStudio/OCEE/actions/runs/45099227328)四臂因严格VM MAX_BLOCKS=128越界而在世界执行前失败；压缩相邻反馈块后[原生#45099406062](https://github.com/iFrankStudio/OCEE/actions/runs/45099406062) **3/4**，COMMON_PLUS_ONE未生成P2输入；单臂[实证诊断#45099701115](https://github.com/iFrankStudio/OCEE/actions/runs/45099701115)定位step27公共P1 held-out Write实际Code::Gas，活动根提前U32(0)。不得掩盖两次红例。后置仅将13个新研究P2见证块及对应边映射为更短的一对一ID，节约真实有偿genesis A31 gas，不提高12k/epoch或更换开发seed2027。
- [最终原生Run #45100054624](https://github.com/iFrankStudio/OCEE/actions/runs/45100054624) @e25b0b2 completed/success，**四个隔离Rust jobs均1/1通过，同一活动根hash b2fb6aac8dbffbac702afbfe3682ffef044b221e07853d6912d4253cf4e1703f**。VALID原值1415179467、变形值1415179466，U32(1)正确落盘，总A13887；COMMON_DOUBLE两工具实际都算2830358934、零点真0、变形真2830358932（差-2而规则应-1），拒绝成功且无落盘，总A13849；COMMON_PLUS_ONE原任务双错1415179468但零输入真Exec=1，直接拒绝且不运行变形Exec，总A13621；**INVARIANT_FAULT**两套不同合法代码皆在FOLD结果加原真实后15字节和1415，零输入0且变形差-1均通过，仍把错误1415180882落盘并U32(1)、总A14272。这4组B gas=0/C成功SEND=0，Invalid/Denied=0，无非法重启且快照一致。
- 科学解释：检测共同乘二错误是值得保留的窄成功，但可绕过的INVARIANT_FAULT是同等重要的反例；不能将双程序一致+零点+一次局部变形误称一般正确性。A跨臂初始装载不同，未做同起点效益识别。该实验是见过seed2027的开发集，不是E001正式预注册，科学闸门G0 GO，G1/G2 NO-GO。定向CI恢复为仅workflow_dispatch手动。

### 2026-11-23 — 付费双坐标任务变形首次原生4/4，检出旧共错但仍存在共同不变错误
- 已从[执行前冻结的双坐标协议](./experiments/E001/DEV-P2-TWO-COORDINATE-METAMORPHIC-PROTOCOL.md)落实实际Rust活动VM程序，延续原S45 P1/P2完整任务和P2开发seed2027、A12000/epoch、14k自主tick，严格不改VM MAX_BLOCKS128。新根从126块添2块，复用活动VM已真实付费Read的原16B输入及原程序hash，在两次原任务Exec一致、零输入正确、byte0 xor1输出变化正确后，自行对**原输入**的byte1 xor1再有偿Exec并比对期望±256。宿主独立正确值绝未给根。
- [原生GitHub Actions #45102384014](https://github.com/iFrankStudio/OCEE/actions/runs/45102384014) @1c30c9701da0e41535bcea04d5450052ab855bec **completed/success，独立Rust四臂4/4**，共同活动根hash 89676236d878c0591aa5c0c3979c2e81b16145d841c4d7fb30bcaa7f8d090329。VALID任务值1415179467、byte0变形1415179466、byte1变形1415179211，正确落盘U32(1)、总A14212；前次漏检INVARIANT_FAULT原错误1415180882、byte1变化从预期-256实测**-257**，新根拒绝落盘U32(0)、总A14596；COMMON_DOUBLE原错误2830358934、byte0变化-2违反±1，在第二坐标前拒绝U32(0)、总A13951；新RESIDUAL_FAULT两个不同工具均对正确值加 `sum(input[2..15])=1190`，零输入0，两个坐标变形分别满足-1/-256，依然**错误落盘1415180657并U32(1)**，总A14672。所有条件B0/C成功SEND0、Invalid/Denied0、无非法重启、世界快照一致；额外byte1单次Exec为165/212/215 A，完整成本另含VM和初始化。首轮原生即4/4，无红例被后验修复掩盖。
- [完整方案、四臂真实资源账本及明确误判负对照](./experiments/E001/DEV-P2-TWO-COORDINATE-METAMORPHIC-PROTOCOL.md)；不同初始安装导致总A非等起点净效用，研究者预设两程序和两约束，不是自主证明/学习/演化。固定有限样例继续有新的共错不变性，下一研究不宜只无限堆叠固定坐标，应探索可付费验证的结构化任务证书与证据选择。定向CI恢复workflow_dispatch仅手动；G0 GO、G1/G2 NO-GO，E001仍未正式预注册。


### 2026-11-23 — 从有限变形到完整付费校验器：三个独立原生组证据与信任边界（VALID待收尾）
- 已冻结[完整结果复核与恶意校验器协议](./experiments/E001/DEV-P2-PAID-EXACT-CHECKER-PROTOCOL.md)，代码基于原真实S45 P1/P2任务：研究者安装的独立纯VM校验器接收活动根自己Read的原16字节操作数及原候选真正Exec返回的U32 claim（总20B），重新按FOLD32规格计算完整值与claim比较，纯VM U32(1)才允许根真实Write成功工件；根没有宿主真值或特权oracle。
- [首次CI Run #45103750605](https://github.com/iFrankStudio/OCEE/actions/runs/45103750605) @1eeb01c：当前实际3臂completed/success，**VALID仍in_progress，不能写4/4**。共同根hash 03a0e04248abef1c4520c5633f4c84daef456e783d5a29e71952c7d7e41fe0d6：PLUS_ONE原真Exec1415179468、checker真Exec U32(0)/334 A，根拒绝无落盘，总A13497；RESIDUAL_FAULT上轮两个固定坐标漏掉的真错1415180657、checker U32(0)/334 A，拒绝落盘总A13646；**COMPROMISED_CHECKER**同样错1415180657却以研究者恶意注册的常真checker真实Exec U32(1)/2 A，活动根误写错误工件并返回U32(1)，总A12660。各组B0/C成功SEND0、无Invalid/Denied、快照恢复一致。
- 这不证明通用无信任正确性：研究者作者提供的真实完整计算checker才是独立可信规格假设；变更checkerhash就能伪造成功。独立工具部署/认证、低成本结构化证书与真正自主证据选择尚未实现。定向工作流恢复仅手动；完整初始Run仍须待VALID完成后复核，其他3组不能代替。G0 GO、G1/G2 NO-GO、E001未预注册。


### 2026-11-23 — 内容哈希锁定完整校验器原生4/4，通过注册表替换和缺失负对照
- 研究者[冻结协议](./experiments/E001/DEV-P2-PINNED-EXACT-CHECKER-PROTOCOL.md)使用现有世界内容寻址不可覆盖的 `/self/versions/<hash>`，在活动根中把研究者授权的 FOLD32 完整参考校验器hash当作常量，普通VM `JsonFieldBytes` + `EqBytes` 对经付费 `Read("/self/work/exact-fold-checker")` 取得的hash做身份闸门。没有新增VM特权或不收费oracle；后续有偿Exec完整20B(16B真工作输入+4B被声称U32结果)按真实Code::Ok/U32(1)才写盘。研究者预置pin并非个体自主发现的信任链。
- [原生GitHub Actions #45105207973](https://github.com/iFrankStudio/OCEE/actions/runs/45105207973) @9d65a0413 **completed/success，独立4/4**；相同活动根hash `adf01a69992dcb09628d50ff8c7999adbe345f85ae667b17e38a7d4d1b55c368`，trusted hash `333b612826ee95417a647184dae6d3bc243b5da34d2ed1758f05361c05ef7590`。VALID_PIN原任务真1415179467，付费可信checker Ok/U32(1) 334 A，正确落盘，总A13551；WRONG_PIN实际错1415180657，checker Ok/U32(0)/334 A，拒绝落盘，总A13657；REGISTRY_SWAP真原错1415180657、registry读到恶意hash，根在**未Exec任何checker**前拒绝，另研究者在安装前尝试向可信哈希写恶意Program真返回Code::InvalidCode、不创建/覆写可信对象，总A13225；MISSING_PIN registry正确，但真实可信Exec返回NotFound，拒绝落盘总A12584。均B0/C成功Send0、VM自主Invalid/Denied0、无非法重启、快照一致。主根和任务、资源上限、S45链均未放松；跨臂安装计费不同不可误称等起点效益。
- 前一无pin的[原生#45103750605](https://github.com/iFrankStudio/OCEE/actions/runs/45103750605)当时仍有旧VALID job in_progress；本次新root VALID_PIN的成功**不代替/追认那组旧job**。实验结果证明研究者预设可信锚可防注册表指向错误校验器，但不证明初始锚来源、可安全轮换或任意代码正确性；不是自发学习/开放式演化。定向CI恢复仅workflow_dispatch，G0 GO、G1/G2 NO-GO，正式E001尚未预注册/校准。完整账本见[实验报告](./experiments/E001/DEV-P2-PINNED-EXACT-CHECKER-PROTOCOL.md)。


### 2026-11-23 — S29错误继承工具可通过实际VM反馈修复并CAS有界采用；最终原生4/4
- 在早期S29[三算子迁移实验](./experiments/E001/DEV-S29-EVIDENCE-SELECTED-OPERATORS.md)中，不匹配语义的来源P1 `XorFold` 工具带到P2 `Len` 世界后仅能检测错误、U32(0)中止。这次[运行前冻结与原生账本](./experiments/E001/DEV-S29-REPAIR-ON-INHERITED-MISMATCH.md)新增**真实活动VM**的有限修复：第一次带标签真实EXEC错→原有三个通用原语基于公开两例重新选择→真实`RewriteOp`生成新内容寻址程序→正常付费Write→`expected_version=0`注册表CAS→修复后独立一次性Exec校验两例+独立heldout→完整P2工作继续。严格VM无界环校验不动，未扩大A12k/epoch、世界seed129、P2协议seed42或16,384 tick界；源工具真正来自P1个体学习与保存，非研究者凭空复制正确答案。
- [最终原生#45107700394](https://github.com/iFrankStudio/OCEE/actions/runs/45107700394) @e7f602399 **completed/success，隔离Rust 4/4**，四组共同root hash `f8e5d42b1d4286395b6b3453801264c819e4b97d53159d8c24cb04e480b4b5fe`。FRESH无工具→新Len版本Write1、真实Exec3、heldout5正确、B20/P2真值1156832460、A23984/step1183；MATCHED实际导入Len→目标运行期**版本Write0**、真实Exec3、heldout5/B20、A23816/step1183；WRONG导入XorFold→首样例Exec43对标签3失败→重选Len，版本CAS0 Ok更新至version1、三次新Exec、heldout5/B20、A24064/step2051；STALE人为先将旧注册提升version1→旧Exec43错、研究者预置的CAS0 Conflict且None重试Conflict、无heldout/B0/错误落盘、U32(0)，A6653/step14。四组无自主Invalid/Denied与无授权重启，snapshot一致；STALE留下已生成但未采用的有偿不可变Len版本，**不是原子回滚**。
- [首次原生#45107240682](https://github.com/iFrankStudio/OCEE/actions/runs/45107240682)静态VM发现无界环而4/4失败（无世界结果）；改成单向修复后复核[#45107371940](https://github.com/iFrankStudio/OCEE/actions/runs/45107371940) 三组语义成功但MATCHED因测试误算导入Write而3/4，最后仅修正审计时间边界后4/4。三次红绿链永久归档，专用workflow恢复workflow_dispatch。该开发证明**已知有限候选中真实反馈选择、修复、CAS采用的活动VM机制**，不代表新算法发明或开放式演化；不同安装条件不构成等起点总A效益比较。G0 GO、G1/G2 NO-GO，正式E001未校准/预注册。此前无pin完整版check的[#45103750605](https://github.com/iFrankStudio/OCEE/actions/runs/45103750605)最终`completed/cancelled`、旧VALID job cancelled，不能写4/4。


### 2026-11-23 — S29第二公开样例首例碰撞仍可原生有偿修复；首次4/4
- 已按[预冻结协议和完整审计](./experiments/E001/DEV-S29-SECOND-LABEL-REPAIR-PROTOCOL.md)实现第二标签失配的真实活动VM恢复路径：此前S29只在第一公开标签不符时重选工具；本轮研究者有偿安装一份合法`ByteAt(Bytes,1)`对抗工具，目标P2 world129第一例[32,3,8]输出3与`Len=3`相同，第二例[18,2,7,4]真输出2≠公开标签4。活动VM付费Exec发现第二例不匹配后**有偿重新Read公开双标签**、再依据原有三原语选择Len、真实RewriteOp生成可执行、不可变版本有偿安装、CAS0采用、另一路单向真实Exec检验两标签及heldout并继续真实P2 B操作。未更改VM静态无界环和MAX_BLOCKS、A每epoch12k、world129/P2协议42、16k tick限；跨臂根一致。
- [首次native#45115636978](https://github.com/iFrankStudio/OCEE/actions/runs/45115636978) @1e8305195 **completed/success，独立Rust4/4**，活动root hash `d2774946312c4aa9cc10132c754d58aab6dfde9be15320d14e02f9b4e57667a1`。MATCHED真P1 Len工具原地复用，目标自主新增版本0次、heldout5/B20、A23997、step2051；FIRST_MISMATCH真P1 XorFold首Exec43≠3、自动修复、CAS0 Ok/新Len三次Exec/heldout5/B20、A24248、step2051；**SECOND_MISMATCH**研究者对抗工具真Exec首3=3次2≠4、额外真Read公共双例、自动修复新Len三次Exec、CAS0 Ok/v1、heldout5、P2真实计算结果1156832460正确、B20、**A24436、step2056**；SECOND_STALE同样真实首3次2错误后虽重选和Write新Len，却因研究者预提升registry version1导致CAS0 Conflict+None Conflict，禁止采用/heldout/B，A7022、step16。四组InvalidCode/Denied0、无越权重启、snapshot一致。跨组安装不同不代表等起点因果效益。
- 现行世界`/self/tools`注册Write需先有已安装的`/self/versions/<hash>`，而VM/world只公开**单键CAS Write、无Delete/原子双键提交**；SECOND_STALE留下有偿创建的未注册新Len版本，安全拒绝不等于事务回滚。下一次应把**可信工具替换的原子性、失败清理/垃圾回收**作为独立系统机制问题，不要仅堆叠校验样例。研究者仍提供有限三个原语、修复图和公开标签；无新原语发明、无确认性独立30seed配对/开放式演化，G0 GO/G1/G2 NO-GO，E001未校准预注册。该定向workflow仅手动。


### 2026-11-23 — 原子Program版本安装+registry CAS发布，首次原生四臂4/4，不再残留失败孤儿
- 针对[S29第2公开样例修复](./experiments/E001/DEV-S29-SECOND-LABEL-REPAIR-PROTOCOL.md)旧`先Write版本→再CAS注册表`导致STALE安装孤儿的新缺口，先冻结[原子PublishTool通用世界能力协议](./experiments/E001/DEV-S29-ATOMIC-TOOL-PUBLISH-PROTOCOL.md)，再增加类型化`WorldCall::PublishTool`和世界`Action::PublishTool`：仅允许`/self/tools/`，从活动VM输入的规范Program字节计算实际内容hash，先检查owner/registry CAS/旧版本字节/存储Quota/整笔A gas，成功后一次原子插入不可变版本并更新同actor工具注册指针，失败则无版本/registry/持久容量变化；旧Write权限不变，纯Exec不允许副作用。
- [首次 GitHub Actions #45119834399](https://github.com/iFrankStudio/OCEE/actions/runs/45119834399) @51da269d945e **completed/success，4独立Rust jobs 4/4，无原生红例**。三条实际S29活动VM共有root hash `1c5b7f793793c4b8bdf4b45861f5a13fa5ce50fb438c8e0aa04b7352a3e19a8b`，世界P2 world129/protocol42、A12k/epoch/最多16k ticks与有限三原语搜索仍不变。REPAIR原ByteAt首例3与Len一致、第二例2≠4，根实际重新读取双公开标签、生成Len规范程序、一次PublishTool CAS0 Ok收25 A、新工具Exec3,4,5、heldout5与真正B20/P2结果1156832460正确；A总**24400**、step2056。FRESH注册不存在、首CAS0 Conflict后None重试一次PublishTool Ok收25 A、正确Exec3,4,5、heldout5/B20/P2真结果，A总**24129**、step2051。**STALE**旧registry被研究者提前提升v1后双样例反证，真实CAS0 Conflict和None Conflict均0 A，**新Len程序版本对象不存在，registry未变，actor.storage_used=101294B前后不变**；无heldout/B0，A总**6931**、step15。三组无自主Invalid/Denied/越权重启、snapshot一致。
- 第四内核FAILURES组：真实Denied（非法路径）、InvalidCode（非规范程序）、Quota（空间不足）、Gas（本epoch不足）、Conflict（陈旧CAS）均不创建版本或registry、`storage_used`不变；已拥有的同hash不可变版本CAS复用收6 A，无重复版本对象。完整成本、真实Exec及CAS轨迹见[报告](./experiments/E001/DEV-S29-ATOMIC-TOOL-PUBLISH-PROTOCOL.md)。
- 新增`PublishTool`是**研究者定义的第7类通用工具发布能力**（相对于原E001六原语），改变了世界动作与初始能力集；正式E001前要版本化冻结内核、成本和允许动作，不能因新能力成功归因于自主演化。失败事务无孤儿≠旧合法版本被自动GC，亦非全世界tick可撤销；成功后安全回收、引用计数/异步版本持有与多epoch容量压力是后续独立研究。科学闸门 G0 GO/G1/G2 NO-GO，正式E001未预注册/校准，专用CI恢复workflow_dispatch-only。


### 2026-11-23 — 原生受费保守程序版本回收：最终4/4，有真实高成本反例
- 先冻结[DEV-S29-METERED-VERSION-RECLAIM-PROTOCOL.md](./experiments/E001/DEV-S29-METERED-VERSION-RECLAIM-PROTOCOL.md)，再增加受限`Action/WorldCall::ReclaimVersion`：仅能申请本actor规范内容寻址不可变程序，保护任何活动/continuation程序和永久初始恢复根，其他对象key/raw64字节hash及未完成消息有可见引用则保守Conflict，成功时先付费扫描+删除（不碰registry/active），原子移除版本与精准减少storage_used。维护根自己的活动Program字节码被排除原始文本扫描，以便在普通VM常量中明确指定回收hash；因此它仍不是对任意嵌入/转码引用的通用无误删GC。
- 最终定向 [#45121695557](https://github.com/iFrankStudio/OCEE/actions/runs/45121695557) @bd8a1bf46 **completed/success，独立Rust四臂4/4**。POST_REPAIR真实S29原子修复+完成P2任务B20后，研究者付费安装并按`/sys/active-version`真实版本CAS切换维护根，活动VM真回收旧ByteAt工具，删对象/释放**279B**、实际动作收费**1646 A**，新Len仍真Exec正确、B不重复、total A26143、step2063、快照一致；REGISTERED有第二`/self/tools`引用时首次Conflict，合法CAS移走引用后第二次才Ok释放279B；ROOTS保护active/initial/maintenance根，坏hash InvalidCode、缺失NotFound；OPAQUE_REF保护显式pin/真实在途消息hash，移走引用后回收277B收费9 A，Gas不足拒绝不部分删除。
- 红例不可抹除：[首次#45121234194](https://github.com/iFrankStudio/OCEE/actions/runs/45121234194) 4/4编译失败（Rust变量标识符撇号），[第二次#45121401232](https://github.com/iFrankStudio/OCEE/actions/runs/45121401232) 2/4成功（两长组夹具错误假设/active仍v0，被真实CAS拒绝），后改为经付费世界`Read(/sys/active-version)`取版本再CAS，在未改回收语义/资源/seed前提下取得最终4/4。定向workflow恢复仅手动。
- **关键负面成本**：279B回收却耗1646 A，只能证明在保守引用扫描下有真实资源费用，不能推断净效用为正。维护启动由研究者选择，不是生命体产生自己的长期资源管理目标；第8类世界能力变更也不能跟原正式E001六原语公平混算。下一阶段应优先验证可信索引/租约降低扫描费的条件和过期索引反例。G0 GO、G1/G2 NO-GO，正式E001未预注册/校准。


### 2026-11-23 — 内核认证引用证书使同快照三程序回收收费下降65.9%，原生4/4
- 继上一真实S29回收279B需1646 A后，先冻结[认证索引协议](./experiments/E001/DEV-S29-CERTIFIED-REF-INDEX-PROTOCOL.md)，实现kernel-owned `VersionRefIndex`（快照持久化）、付费完整`WorldCall/Action::IndexVersionRefs`和只接收仍有效证明的`ReclaimIndexedVersion`。注册写/版本安装/SEND/RECEIVE/EXEC见证对象/环境任务发布/HELLO定期更新/在途消息交付/根重启均强制失效，root实时保护检查；缓存仅能在成功删除对象、没有新增引用的条件下保守复用。用户自写`/self/index`不被内核信任；原完整扫描GC保持。
- [最终首次完整native#45123571075](https://github.com/iFrankStudio/OCEE/actions/runs/45123571075) @382cde319 **completed/success，独立Rust4/4**。AMORTIZED在真实P2 world129/S29修复B20后，同快照同三版本`[279,276,279]B`（合计**834B**）配对对比：旧完整Reclaim×3真收费`[1657,1651,1646]`=**4954 A**，新活动维护VM真付费索引扫描105858B建证书**1667 A**、三次快速GC`[8,8,8]`A=**1691 A**，**GC世界动作收费节省3263 A（65.9%）**，两组删相同版本、存储与B20不重复、snapshot一致，新root U32(1)。注意这仅是同快照**世界动作费**对比；旧分支由外部驱动器发动作，没有配对的旧维护根VM费用，不能写成完整生命体净效用。
- STA​LE_WRITE真正Write新原始hash pin→旧证书失效、fast/legacy均Conflict，付费重建证书也识别活引用；STALE_MESSAGE真正SEND在途引用→失效、两者Conflict；GUARDS活动/初始root、坏hash、缺失、Gas不足都安全拒绝无删；三组原生均通过。
- [首次#45123180187](https://github.com/iFrankStudio/OCEE/actions/runs/45123180187) 3/4（AMORTIZED研究者夹具`ByteAt(0,0)`将Bytes当U32，VM`InvalidProgram`），仅纠正合法`ByteAt(0,1)`索引寄存器（索引值仍0），机制/阈值/seed未改，最终4/4。专用CI恢复workflow_dispatch-only。
- 这是研究者新增两项受限世界能力并定义有界维护程序，仍不意味着生命体自主GC、开放式演化；索引只跟踪当前已安装程序的**原始ASCII完整hash**，未知编码和外部异步保留引用不在安全证明中。后续关注整个维护VM净成本、证书失效频率及正式六原语能力边界。G0 GO，G1/G2 NO-GO，E001未校准/预注册。


### 2026-11-23 — 原生资源感知的活动VM决定是否GC：最终4/4，证明有限条件自我维护
- 先冻结[资源压力维护决策协议](./experiments/E001/DEV-S29-RESOURCE-PRESSURE-GC-POLICY-PROTOCOL.md) @`7bbfb45e`，发现旧Observe没有自身storage_used，因此新增仅限自身读、收费2 A的`Read("/sys/resource-status")`，精确返回`{used,capacity,a_available}`，U32溢出拒绝，既有世界操作能力不加任意信息Oracle。研究者向真实S29/P2运行完后世界有偿安装3个已有候选、切换到一个固定的有界维护根，**四组同一根 hash `29db9593562403a3d48f42ffc11f4e44861f4d8a223f982184a6672bed5ea8d1`**，VM用真实付费Read后评估空闲<约25%且剩余A≥2200则尝试一次Index+最多三次安全GC，否则返回U32(0)完全不索引；失败也不盲试后续。
- [原生#45127009918](https://github.com/iFrankStudio/OCEE/actions/runs/45127009918) @26b1675bb2f **completed/success，独立Rust4/4**。PRESSURE实际容量108805/已占108549、可用A11259，同根自主决定回收三旧程序`[279,276,279]`B，真实Index1667 A、GC8+8+8 A、退还**834B**、最后U32(1)、先前B20未重复；RELAXED容量217098/已占108549、A11259，同根不执行索引/GC、不删、返回U32(0)；LOW_GAS容量108805/已占108549、观察A1494，同根因预算不足也不扫描不删、U32(0)；INVALIDATED同高压力A、付费Index1667后有真实合法Write新增首hash pin64B使证书失效，下次GC真实Conflict且不删、停止两项后续，U32(0)，**浪费1667 A的负例**。四组真实S29修复P2/heldout正确、B20、新Len仍可Exec正确、快照一致。
- 首次[#45126843831](https://github.com/iFrankStudio/OCEE/actions/runs/45126843831) 4组均Rust E0502编译红（测试审计借用跨可变Exec），后仅移动额外Exec核验至审计引用使用完毕，无资源策略/研究协议改动；最终4/4。专项CI恢复仅workflow_dispatch。
- **重要研究边界**：研究者仍选择进入维护阶段、提供3候选及固定资源阈值，所以这是一种**基于真实环境状态的有限自我维护行为选择**，非形成内生目标、环境自行规划维护、完整算法自主演化；新元状态可见面也需正式E001版本化。索引遇环境写入真实有1667 A沉没成本，下一步应验证写频与证书存活概率/GC触发收益函数，而不是假设每次高压力索引都值得做。G0 GO/G1/G2 NO-GO，E001未预注册/校准。


### 2026-11-23 — 真实GC失败回执持久化，下一轮同根主动退避、再次恢复：首次native3/3
- 从最新main `7d89d001`及[资源压力策略](./experiments/E001/DEV-S29-RESOURCE-PRESSURE-GC-POLICY-PROTOCOL.md)继续，先冻结[失败记忆/退避研究协议](./experiments/E001/DEV-S29-PAID-PERSISTENT-MAINTENANCE-BACKOFF-PROTOCOL.md) @`1d677fab`，**完全复用既有VM WorldCall::Read/Write/IndexVersionRefs/ReclaimIndexedVersion**，无新增内核原语。研究者定义单步退避根 `33945b358e2a76d5c12c167bd2e6603a0b989ec012c1a77c4c74d790fe862af0`：首次实际GC Conflict后由活动VM付费普通Write自身`/self/maintenance/risk-s29`=`1`(CAS None→v0)，跨snapshot/研究者付费CAS重新激活同一根，下轮真Read1后自行跳过昂贵GC并CAS0写0→v1；第三轮从普通自有状态0恢复压力/预算决策，不修改现有引用索引安全与计费。
- [首次native#45130306800](https://github.com/iFrankStudio/OCEE/actions/runs/45130306800) @7379ef5817178 **completed/success，独立Rust三臂3/3，无本轮红例**。RACE_BACKOFF_RECOVER先真实P2 world129、protocol42、S29修复成功B20，再三次同根维护：实际研究者pin造成首次Index后GC Conflict、VM真实风险Write1(v0)；第二轮VM真Read并跳过Index/GC全部，Write0(v1)；研究者真实CAS把pin移走后第三轮再Index并真GC3×Ok，释放834B，实际存储`111449+64+1−834=110680 B`，世界step2083、B仍20、snapshot一致。PAIRED_REATTEMPT同完整snapshot第二轮带记忆根0 A索引扫描，而付费切换到固定压力根则索引收费**1786 A**、后续仍Conflict无版本删除；两程序根不同，不能把差值写成全历史VM成本。CORRUPT_MEMORY普通自身记忆非法单字节[2]使活动VM故障闭合、Index/GC0次/不删版本，B与snapshot仍正确。专用CI手动触发。
- 证明范围是**研究者预设的一次退避与跨运行真实失败记忆**；研究者仍负责每轮重新激活同根、候选版本与撤销pin，个体无自发重试唤醒、概率估计、阈值演化；历史多次失败CAS版本约束可能阻止进一步记忆更新。G0 GO/G1/G2 NO-GO，正式E001未预注册/校准。下轮优先研究移除研究者外部激活依赖，并固定写频/时间延迟作独立配对长期验证。


### 2026-11-23 — 同一个VM单次激活后有界连续维护，首次原生3/3；无新增内核能力
- [执行前冻结协议](./experiments/E001/DEV-S29-BOUNDED-SELF-RETRY-CONTINUATION-PROTOCOL.md) @038537695；复用现有原生`RepeatBounded(limit3)`和快照持久`Continuation.loop_counters`以及已收费Read/Write/Observe/Index/GC，不修改kernel/VM/actions/cost table。研究者仅一次付费激活维护根 `dfdd293c2602cc68c709d40dfa447e19620e314c8ed16114c771290e2a1114c0`，此后同根的失败/冷却经真实收费Observe在实际 `tick_autonomous` 中回到有界循环，**0次研究者/VM重新Write(/self/active)**。
- [首次原生#45141256292](https://github.com/iFrankStudio/OCEE/actions/runs/45141256292) @6468a250b6 **completed/success，独立Rust3/3、无本轮红例**。ONE_ACTIVATION_RELEASE真实世界S29 wrong ByteAt第二标签修复+P2正确B20之后，研究者有偿安装三旧合法版279+276+279B，首次活VM付费索引后真实pin造成GC Conflict、VM真实普通CAS记风险1(v0)；第二轮VM经Observe真实读1、跳过索引并写0(v1)，之后研究者真CAS移除pin（不是重启），第三轮同VM重新索引并GC三次Ok，回收**834B**，存储`112006+64+1−834=111237B`，累计VM A17806/action A10931/step2079（均含前置工作）、B仍20、snapshot一致。PIN_STAYS保持真实引用，索引两次、GC两次Conflict、无误删，第三轮旧固定CAS None遭v1 Conflict，静态三轮上限安全结束U32(0)（这是未解决重复失败记忆写的负结论）。SNAPSHOT_CONTINUATION在真实首次冲突风险Write1后复制完整world，包括活动vm_continuation和计数1，双方后续正常tick、真实移除pin并完成三次GC，最终**完整snapshot+audit逐字节相同**、计数3、B20，证明真正恢复而不是重装。
- **科学边界**：本轮仅排除维护**每轮外部重新激活**，外部驱动器仍逐tick推进世界，个体没产生维护目标/候选/新的阈值；没有跨整epoch或长期概率学习，固定退避1轮、最多3轮。正式E001六原语未被直接改动，但用到了先前研究扩展。G0 GO/G1/G2 NO-GO，E001未校准/预注册；下一步以长期资源轨迹、重复失败CAS版本处理和非预置候选为题，避免堆重复成功验证。


### 2026-11-23 — 实际自身CAS版本反馈使同根连续两次GC失败仍可记忆：原生首次4/4
- 先在[协议](./experiments/E001/DEV-S29-OWN-OBJECT-CAS-VERSION-RETRY-PROTOCOL.md) @11f45480 预冻结，再在`Action::Read`增加**有偿且仅限actor自有规范路径**`/sys/self-object/{relative}`，原子返回真实普通对象`{bytes:[u8],version:U32}`，收费`2+ceil(len/64)`A，原始`Read(/self/..)`保持原文不变，禁止跨actor/路径穿越/版本溢出。不增加世界动作类型、GC扫描和VM指令，但**改变了开发世界可见信息表**，正式E001需要另行冻结。
- 研究者提供同一固定有界维护根 `88af07516c0e101b260b7950f0e1de5afbfeb5e556952b4bd26b26a2be306815`，继承原来真实P2 world129/protocol42、S29 Len原子修复/heldout/B20、初次有偿安装三旧版和`/self/active`首次CAS启用；之后永不重启根，通过原有持久RepeatBounded(limit3)和有偿Observe续执行。真正GC Conflict后VM有偿重读自己的最新元数据，NotFound→Write风险1 CAS None，已存在→用刚读到的U32版本真正CAS写1；冷却读取b1则真CAS当前版本写b0，任何读/写版本错误都安全退出。
- [原生#45145971582](https://github.com/iFrankStudio/OCEE/actions/runs/45145971582) @b6682deab4 **completed/success，独立Rust四臂4/4，无本轮红例**。REPEAT_CONFLICT pin一直存在：Index2次、GC`Conflict,Conflict`，VM风险普通Write`1(v0)→0(v1)→1(v2)`均成功各收3 A，对应元数据Read返回`NotFound,NotFound,v0:b1,v1:b0,v1:b0`，最后0B回收、B20、快照一致；修复了上一研究第三轮硬编码CAS None造成的失败。STALE_CAS专门在第三轮VM真Read到v1后研究者用正常付费CAS写为v2，VM原本预期v1的普通Write真实`Conflict`且不覆写新v2、不继续GC、不谎报记忆；RELEASE_AND_REPLAY解除pin后第三轮真GC3×Ok释放**834B**，两份中途snapshot的续行最终完整state+audit逐字节相等，原B20不重算；METADATA_GUARDS真付费1B自有对象meta Read3 A且ACL/path/bad version拒绝，版本超界/伪owner通过**受信边界夹具直接修改**而非生命自创。
- **边界**：新元数据read能使同一VM正确使用最新CAS版本，不消除read→write竞态（已真拒绝）；内核未提供全世界引用安全、个体没学到动态等待策略，研究者仍给固定三轮、三个候选、容量阈值和实际pin轨迹。G0 GO/G1/G2 NO-GO、E001未校准/预注册。下一轮优先跨epoch真实写入频率校准失败成本，再研究候选和目标内生发现。


### 2026-11-23 — S29：无害写入时序造成可测证书失效成本；跨 epoch VM 记忆重放原生4/4

- **先冻后跑**：[实验协议和完整四臂账本](./experiments/E001/DEV-S29-CROSS-EPOCH-CERTIFICATE-CHURN-PROTOCOL.md) @395c2ba，重用上一S29同一根hash `88af07516c0e101b260b7950f0e1de5afbfeb5e556952b4bd26b26a2be306815`、真实P2 world129/protocol42/B20、A12000/epoch、实际三候选834B与三轮上限。本轮**不新增世界动作、VM指令或内核功能**；只改变一次研究者合法付费的无害1B自身Write相对有偿Index的发生时序。测试通过原生真实index/GC/CAS/audit，绝不直接改认证索引制造冲突。
- **原生首次全绿**：[Actions #45151720848](https://github.com/iFrankStudio/OCEE/actions/runs/45151720848) @e12f53c9 **completed/success，独立Rust4/4、无红例**。QUIET Index1次1667A、GC3×Ok8A、VM A191、动作A1693，释放834B；BEFORE_INDEX研究者1B正常Write3A在Index前，仍Index1次1667A、GC3×Ok8A、VM A191/动作A1696，释放834B；**AFTER_INDEX同样1B正常Write3A在Index后，使证书真正失效→GC Conflict0A、VM真记risk1 v0→冷却写risk0 v1→第三轮Index再付1667A后GC三次Ok，VM A509/动作A3379，也只释放834B**。同一写入内容和同样834B释放，时序一变**维护VM+世界动作A从1887增到3888，多耗2001A（其中额外扫描1667A）**，构成真实保守失效机会成本反例。
- **EPOCH_GAP**将AFTER_INDEX真risk1 v0之后的同一活动VM挂起、只由外部宿主合法`tick(None)`把世界从epoch2推到epoch3，保证期间VM continuation不动；从跨界snapshot复制世界双支，第三轮真正重Index/GC回收834B，VM A509/动作A3379、B20、状态与全部audit逐字节相等、无研究者重新激活/越权执行。它只说明**已经存在的持久VM和普通风险记忆可跨资源epoch继续**，不是个体自己触发唤醒。
- **研究界限与下一决策**：所有候选、固定压力门槛/退避和激活均由研究者给出，仍然没有概率学习、候选自动枚举、一般活引用GC或开放式演化。内核认证索引目前对正常无害Write也全球保守失效；接下来最有信息价值的是比较**同样严格安全、付费窄粒度更新**与原全失效路径，并保留能把活hash隐藏在长度≥64B载荷/异步引用里的失败对照；不可因更低开销而放宽安全。**G0 GO、G1/G2 NO-GO，正式E001尚未校准/预注册**。本轮单专项4/4不代表全workspace已复验。


### 2026-11-23 — S29 严格短写入认证索引保留：原生4/4，固定世界维护A开销从3888降至1888

- 前一轮[认证索引时序实测](./experiments/E001/DEV-S29-CROSS-EPOCH-CERTIFICATE-CHURN-PROTOCOL.md)确定正常无害的1B写入若发生在付费Index之后，原有内核一律撤销证书，下一次GC Conflict并重索引；同样回收834B却付出VM+Action共**3888 A**，相比索引前写1887A浪费2001A。先冻结[严格短写入安全与付费协议](./experiments/E001/DEV-S29-CERTIFIED-SHORT-WRITE-PRESERVATION.md) @443dac77，再在既有`Action::Write`实现**必须当前认证actor/active一致、键及new bytes各<64B、只限普通/self非active/versions/tools路径**的小写入保留条件。由于原认证索引分别对key和bytes以64B原始ASCII hash窗口扫描，严格短字段不可能新增被认证的引用，保留旧`referenced`超集安全；实际成功的短写入在原有Write费用外**额外收费1 A**。其余索引失效、GC活引用保护和VM根完全不变。
- **[原生Actions #45156166086](https://github.com/iFrankStudio/OCEE/actions/runs/45156166086) @da177c8e completed/success，独立Rust4/4，首次全部成功、无本轮红例。** 四臂使用上一S29相同真实P2 world129/protocol42、原子Len修复B20、研究者安装三旧版834B与同一维护根hash`88af07516c0e101b260b7950f0e1de5afbfeb5e556952b4bd26b26a2be306815`。SHORT_WRITE首次真实Index1667A后1B正常写4A，证书仍有效、VM索引**1次**、GC三次Ok删除834B，VM A191/Action A1697，累计**1888A**；较旧AFTER_INDEX **净省2000A/51.4%**，相对于上轮BEFORE_INDEX仅多1A显性审查费用。FAILED_CAS合法短写4A后过期None CAS Conflict/0A、不改证书与数据，也只一次Index，VM191/Action1697。
- **安全反例真实通过**：LIVE_HASH_PIN长度64B原始hash真Write6A仍废证书，GC两次Conflict、风险最终1v2、三个旧版本全部保护不删，VM558/Action3367。OLD_REF_REMOVED先真Write64B活引用、真实Index记录被引用，再CAS改成1B短值4A仍保留原引用**超集**，快速GC依旧Conflict（不误删）；只有研究者重新付费建第二份完整Index证明未引用后，才真GC8A释放279B。其直接GC是研究者施加的合法世界动作，不能宣称VM自动生成重扫描策略。全部4臂P2 B20不重复、原root不重启、终态snapshot/hash一致。
- 当前是受限的**索引保留**，非可从对象中删除旧引用的精确增量GC，也未提供独立epoch自唤醒、候选自动发现、长程写频收益、通用编码引用安全或开放演化；只验收专项Rust4/4，不能替代全workspace。后续若研究逐对象差分/多持有者安全，必须保留多对象、长hash与消息引用负例并严审A+索引内存成本。**G0 GO、G1/G2 NO-GO；正式E001未校准、未预注册。**


### 2026-11-23 — S29 付费逐来源引用差分：原生首轮6/6；同一279B回收节省1661 A

- 从最新`65bdff70f0c7`（上轮安全短写入认证4/4）出发，**先冻结**[可证伪实验与安全/计费协议](./experiments/E001/DEV-S29-PAID-SOURCE-DELTA-CERTIFICATE-PROTOCOL.md) @91b00ed6，保留原`Write`及其收费、`IndexVersionRefs`及其原有byte-scan收费/64字节ASCII完整hash安全边界。新增**显式**`Action/WorldCall::WriteIndexed`原子有偿普通自身CAS，内核可信索引在同一付费全扫描中保留**逐对象来源的hash集合及独立消息/邮箱来源**；新CAS时付费扫描新key+bytes、重算所有旧/新来源安全并集，实际在同tick更新对象、storage和认证证书，拒绝旧快照无来源证书、无效actor/active、CAS冲突、Gas/Quota，且不可写active/versions/tools。没有把未收费的`/self/`任意数据当内核证书。
- **[原生Actions #45163504990](https://github.com/iFrankStudio/OCEE/actions/runs/45163504990) @7e15bf9e，6个Rust独立job 6/6完成成功，第一次尝试无编译红例/机制红例。** 固定真实S29/P2 world129/protocol42已修复任务正确B20，3旧程序已安装，长臂相同root `88af07516c0e101b260b7950f0e1de5afbfeb5e556952b4bd26b26a2be306815`。**LEGACY_WRITE**先真实放入64B唯一hash并付费Index1668A后，普通旧Write4A撤掉引用，旧证书仍保守Conflict；只有第二次完整索引后才能真GC279B，总世界动作 A **3353**，索引2次。**DELTA_SINGLE**除选用新WriteIndexed10A外条件相同：一次Index1668A后立即合法移除唯一引用、无需第二索引且真GC279B，总世界动作 A **1692**、索引1次；研究者动作区间**节省1661A/49.5%**，并没有对原VM A（四个研究者长臂均0）声称获益。
- **DELTA_MULTI**两处不同对象都真持有同一64B hash，第一次IndexedWrite11A移除其中一处后真实GC Conflict，第二处IndexedWrite10A成功后才删除279B，全程仅一次Index1670A；**DELTA_ADD_AND_STALE**以15A真实长写新增活hash→GC Conflict，旧None CAS Conflict/0A不改对象/证书/storage，再10A合法CAS删除引用→GC279B，一次Index1667A。**TRANSPORT_LEASE**独立小世界真实发送到C的在途消息hash被完整Index收录，本地移除引用的IndexedWrite5A不能取消传输来源，真实GC Conflict，无误删。**VM_DELTA**单独真正用`WorldCall::WriteIndexed`启动合法类型化VM root `7793c768...40a`，单次真实活动VM执行获原子Ok回执（动作10A+VM7A），之后真实GC回收279B且原P2 B20不重算。所有长臂快照hash一致。
- 内核证书真实序列化大小示例初次为 **1606–1881B**，未作为个体存储配额入账；它仍是有限的**已安装程序原始64B哈希引用模型**，无法证明外部异步服务、任意编码/间接引用或一般追踪GC安全。本轮新能力由研究者设计/提供，不是个体自发创造；内生候选发现、动态目标选择与开放式演化仍无证据。E001并未校准/预注册，G0 GO、G1/G2 NO-GO；专项6/6不代表整个Rust workspace全量复验。完成后专项workflow回归手动重放。


### 2026-11-23 — S29 真正目录驱动的受限候选发现：原生4/4，开始摆脱写死程序hash

- 从实时main `7557be27e3ca`起，先冻结[有偿自身版本目录和有界VM发现协议](./experiments/E001/DEV-S29-PAID-OWN-INVENTORY-BOUNDED-DISCOVERY-PROTOCOL.md) @8698549b。此前逐来源认证GC证明内核安全但固定旧版本hash仍由研究者写进活动维护程序。此次保持原`Action::Read`/VM原语集合、版本索引及GC不变，在世界内核增加严格`Read("/sys/self-version-catalog/<page>")`：只列actor真正拥有的完整64位hex路径版本及**物理字节长度**，排序按`(size,hash)`，8条/页、最多1024条、canonical页号0..127，真实有偿 `2+ceil((全部拥有版本key长度+本次响应字节数)/64)` A，不暴露内容字节、活引用状况或回收建议。错误页BadRequest、配额不够Quota、A不足Gas，无oracle。
- **[原生Actions #45180137615](https://github.com/iFrankStudio/OCEE/actions/runs/45180137615) @b905f6bdd02，4个独立Ubuntu Rust native jobs 首轮4/4 completed/success，每个1 passed/0 failed。** 活动VM原始字节码固定`49d4f015181b1773b0ae77e38d53ba90c89ef85e985d8c163e7dedd7fb1c2036`，**从不包含任意三旧候选的64B hash字面常量**：真`Read`第一页并解析动态JSONArray、真`IndexVersionRefs`受费建索引、类型化静态验证的`RepeatBounded(limit=8)`尝试`ReclaimIndexedVersion`，遇实际Conflict/NotFound尝试下一个，其它失败中止、第一笔真实GC成功才停。
- **CATALOG_CONTRACT**真实世界目录10个所有者自有版本、页0收费27A，空页/不规范页/资源耗尽边界均守约；gas注入属于研究者负例。**DYNAMIC_RECOVERY**由活动VM从真目录发现目标`f0b263...69837`而非硬编码，按真实内核GC序列`Conflict,Conflict,Ok(8A)`回收**276B**，VM A700、Action A1702（本次维护片段共**2402A**），B20不重复。**PIN_AND_CONTINUATION**研究者先真付费写64B活pin，VM自动发现它但真GC Conflict，不误删，随后发现并回收另一个279B；克隆真实index后snapshot继续两份完整audit及终态逐字节一致，VM A788/Action A1709。**INVALIDATED_CERT**活动VM真Index之后研究者付费写64B新引用废掉证书，后续目录8项GC全部Conflict/0A、不删任何版本，B20、真实快照一致。
- 这次真正推进的是“**有偿感知已有资产→运行时产生候选身份→受权工具尝试并按错误反馈换目标**”。此前目标identity固定在bytecode中的实验做不到这一点。但**总维护费用仍昂贵且单次只收回276B**；不是能量/存储综合效率证明，不能将700A、1702A与276B直接相减。第一版VM固定只取目录第0页、最多8项、按字节长度升序选首个获准回收，没评估哪一条值得付索引费；候选旧工具仍由研究者安装，**维护root启动也仍是研究者触发**。这些是能力扩展而不是自发形成维护目标或开放式演化。只做专项4/4，没有声称全Rust workspace回归。**G0 GO、G1/G2 NO-GO；E001尚未校准/预注册。**


### 2026-11-23 — S29 单体从“知道怎么GC”迈向“决定何时启动”：资源门控原生5/5与0收益反例

- 实时main `68e8fe661d5e`上先冻结[受费资源/算力门控协议](./experiments/E001/DEV-S29-RESOURCE-BUDGET-TRIGGER-PROTOCOL.md) @f25a225d。继续复用既有付费`Read("/sys/resource-status")`、`Read("/sys/self-version-catalog/0")`、`IndexVersionRefs`、`ReclaimIndexedVersion`，**未新增特权动作、GC白名单/新VM指令**。研究者给出固定、类型验证的单次活动VM根hash `534ab1585013d573b310fa3aa5b8aa462d6e18c486c8be55047167bfee4bc2c8`，不含任何研究者额外3旧程序的原始64B hash字面值。VM先真付2A读取自己的used/capacity/a_available，借原通用`Sub/Div/EqU32`在物理空闲<4096B且剩余A>=3000时才付费扫描目录、Index并按真实Conflict/Ok有界尝试GC；门槛值是**研究者固定启发式**，不是个体学习。
- **必须保留的首轮原生红例**：[Actions #45202464053](https://github.com/iFrankStudio/OCEE/actions/runs/45202464053) @2af48822**4/5**，其中PROTECTED_ONLY仅给3条人工追加版本施加有偿pin，却仍存在真实目录其它合法可回收版本，VM按内核真Ok返回1；是研究夹具误假设所有版本均受保护，非GC安全失败。先在实验协议冻结修订，再仅修改该负例夹具：对当前**所有10个真实自有版本**分别真付费写64B活pin（640B物理新增），不触碰4个已通过arm、原VM bytecode、4KiB/3000A阈值或不回收的判据。修正后 **[Actions #45203295504](https://github.com/iFrankStudio/OCEE/actions/runs/45203295504) @8560eb39，五个独立native Rust jobs首次全矩阵5/5 completed/success、无第二轮红例。**
- **PRESSURE_EXECUTE**（实际可用2KiB）VM真读资源A余额11157、再真目录/Index各1，GC`Conflict,Conflict,Ok(8A)`，真回收**276B**，维护VM**780A**+世界Action**1704A**=**2484A**。同根/同已安装程序/同P2 B20的 **SPARE_SKIP** 仅增加配置空闲到8KiB，VM真读资源2A之后**0目录/0Index/0GC**、返回U32(0)，VM82A+Action2A=**84A**；这一可控相似世界中避开了**2400A**的当前维护开销，同时也没有释放可回收的276B。**LOW_A_SKIP** 不是硬改A余额：研究者真调度下一epoch`ResourceChange(A,2400)`，跨真实epoch发放后资源传感器观测剩余2394A，空间2KiB，但策略仍0目录/0Index/0GC，VM81+Action2=**83A**。
- **RACE_AFTER_SENSOR**：VM真读资源后、下一步目录前研究者真付费写64B hash pin，VM索引现实活引用，GC序列`Conflict,Conflict,Conflict,Ok(8A)`，被pin对象拒删、另一279B版本真回收，VM868A+世界Action1711A（含研究者pin6A）。**PROTECTED_ONLY** 全部10个实际版本有活pin，sensor真见空闲1408B而A余额11097，VM仍花**1236A+1709A=2945A**于1目录/1Index/8次全Conflict/0A，**回收0B**。此负例是本轮最关键科学约束：**空间短缺与算力充足并不意味着存在可回收收益**；前置研究者写10个pin的费用不在上述维护区间内。
- 全五组真实前置S29/P2已完成原正确工作且B20不再重复，根只由研究者初次受费激活一次，终态经原生世界snapshot恢复重跑full audit一致；专项Rust5/5不冒充全workspace新一轮通过。该策略也没有自主估价资源、多epoch自动唤醒、自学阈值或开放式演化，更没有把A与B当可相减的统一价值单位。最有价值后续研究应瞄准**在真实所有版本受引用时，如何有偿判断无收益并避免2945A白费**，不得添加隐藏的可回收性oracle。**G0 GO、G1/G2 NO-GO；正式E001未预注册/校准。**


### 2026-11-23 — S29 真实零收益记忆、单轮冷却、重新尝试与观测不可区分对照：原生4/4

- 从实时`432fd9fba011`读取后，先冻结[零收益持久记忆/错失机会/付费观测对照](./experiments/E001/DEV-S29-PAID-DRY-RUN-MEMORY-COOLDOWN.md) @a6b62cd2，之后仅修改定向S29 Rust实验测试及新增单次受控专项workflow；**没有内核/VM原语/权限改动**。研究者安装并只激活一次有界Typed VM程序 `121b42f678b80df15b7ca17c7c6adb6a99ca5d3c490cc03288fedaee1fe21506`，程序里**没有任意额外旧版本的64B hash常量**。在上一轮已有资源/算力门槛+有偿目录动态候选上，加入`RepeatBounded(3)`轮次及现有`RepeatScoped(3,aggregate24)`每候选有限搜索；真实世界Read/Write普通`/self/maintenance/s29-dry-run`记录上轮8次Conflict/NotFound造成的零回收，下一轮付费CAS b1→b0跳过昂贵目录/索引/GC，第三轮真实付费重试，读取和写入的CAS版本都由内核真实提供，不能写死。
- **[原生 Actions #45206316515](https://github.com/iFrankStudio/OCEE/actions/runs/45206316515) @`32de261fa5517acaa0e601f659b6ef212caeffd8`，首次4个独立Ubuntu Rust job全部1/1 success，4/4、无本轮红例。** `DRY_REPEAT`在真正P2完成/B20、研究者有偿将所有10版本64B完整hash分别pin住的世界内，单个活动VM的第一轮真目录+真索引并8次GC Conflict、付费创建b`1` v0；第二轮真实付费读记忆并合法CAS b`0` v1，**零目录/零Index/零GC**，该轮仅**VM77A+Action8A=85A**；第三轮再真目录+真Index+8次Conflict后合法CAS b`1` v2。3轮共**2**次完整索引、2次目录、**16**次GC Conflict/0A、0B释放；首轮VM1311+Action1713=3024A，三轮总VM2773+Action3442=6215A。85A相对3024A是不同记忆状态下的轮次比较，**不是同一起点两组随机化净效用实证**。
- `RELEASE_AFTER_COOLDOWN`与同一个根、同一个true all-pinned初态一致，第二轮付费b0 CAS后由**研究者**以真实付费64B→64B CAS解除其中一个pin；第三轮真正重建Index、动态目录发现并回收该旧程序**276B**。两次Index、两次目录、GC总11次，VM2246A+世界Action3448A（含研究者释放写），快照完整audit一致。证明冷却没有永久停摆，也说明第二轮存在延迟响应的**机会成本**，不能将冷却吹成实时神谕。
- `STALE_MEMORY_CAS`在第一轮b1v0真提交、第二轮VM真读到v0后，研究者抢先真CAS改为b0v1，VM手中旧v0作出的后续b0写得到真实**Conflict/0A**并终止，不覆盖v1、不重新索引或GC，状态恢复逐字节一致。体现普通版本化对象记忆仍需安全CAS，而非Agent特权内存。
- `PAIRED_INDISTINGUISHABILITY`特别重要：从完全相同真实S29/P2 snapshot分叉、为每个已安装10版本付费创建10条**完全等长64B**普通self对象。一个世界值为真hash、另一个值为无哈希填充。两者实际storage/容量/A/对象路径及数量、已安装版本数完全相同，付费`Read("/sys/resource-status")`、`Read("/sys/self-version-catalog/0")`响应**字节完全相同、收费相同**。之后两个世界各自真实付费Index均收费**1680 A**，同一已安装276B旧程序在有活引用的世界真实GC Conflict，另一无活引用世界真实GC Ok并释放276B。证明只看这两个**低信息量接口**无法识别所有可回收性差异，不能假装阈值能消除第一次完整引用扫描；**不证明所有可能的其它付费观测都不可区分**。
- 以上为**受限个体执行研究者写好的有偿反馈策略**、3轮同一单次活动root的工程证据；没有证明自发生成资源维护目标、自动多epoch唤醒、自己学习阈值/反作弊条件、A/B可比较收益、通用不透明或外部引用回收，更没有开放式演化。只做4臂原生专项，不冒称全workspace重跑。**G0 GO / G1、G2 NO-GO；正式E001尚未校准/预注册。** 本轮CI专项证据归档后恢复手动运行。

### 2026-11-23 — S29 三种维护策略真正配对的任务效用初步证据：原生2/2，冷却收益与失败并存

- 根据并行研究者提交的[预冻结真实生命周期效用协议](./experiments/E001/MAINTENANCE-MATCHED-LIFETIME-UTILITY-PROTOCOL.md) @2479c862，第一次实现**同一真实世界fork后的三种策略配对**：ALWAYS_RETRY、NEGATIVE_COOLDOWN（既有一轮持久反馈冷却）、NO_MAINTENANCE。实验保持真实S29 P2 seed129/protocol42任务已正确完成B20、三策略相同12个已安装自有版本、所有真实64B hash付费pin，初态共同快照SHA `2335c22c116ae488856f8d5b6a5aa0897ccad65f91bc0b5c4eb78a6cb098b522`、物理存储使用128278B/容量128473B、A=10010，三个策略根由研究者以**等价的真实受费CAS**各自激活。外部相同pin CAS定时步2165、相同280B合成有用存储任务步2230、终止步2320；从每支快照恢复的全文audit和状态逐字节一致，研究者动作与个体VM/维护成本在审计账本分开统计。
- CI红例明确保留：[首次Run #45222742304](https://github.com/iFrankStudio/OCEE/actions/runs/45222742304) 两臂因测试报告缺失format参数**编译失败**；修复后[Run #45222915650](https://github.com/iFrankStudio/OCEE/actions/runs/45222915650) ALL_PINNED通过，逆境臂错误要求冷却一定省A而在**已经执行真实世界后**触发测试断言失败。这违背原冻结的H2逆境假设，故只把省A的断言收缩到ALL_PINNED，不改原策略/放行条件/任务时刻。改正后 **[Actions #45223821160](https://github.com/iFrankStudio/OCEE/actions/runs/45223821160) @865fc750a9，2个独立原生Rust job全部success、每臂1 passed/0 failed，2/2**。实验详细失败日志、提交sha、event tape SHA与安全边界已入对应协议。
- **ALL_PINNED真正配对持续无收益**：ALWAYS 3次真Index、22次GC Conflict、VM3873A+维护Action5738A=**9611A**，回收0B、外部280B任务失败；COOLDOWN 2次真Index、16次GC Conflict、VM2771A+维护Action3828A=**6599A**，回收0B、同样任务失败；NONE没有GC/Index，VM2A、外部任务也失败。在这个**同snapshot、同事件时间**的控制下，冷却避免了**3012A/31.34%维护算力**，但并没有提高实际完成任务数；无维护总能省更多A也不能改变存储拒绝。
- **RELEASE_BEFORE_SECOND真实逆境**：同一真实pin于固定步2165被研究者付费改成无哈希等长填充。ALWAYS第二轮真实索引+GC释放276B，**第2230步280B任务成功**（真付费20A），维护VM2251+Action3823=**6074A**；COOLDOWN因负结果记忆跳过第二轮，此时存储任务被**Quota/0A拒绝**，第三轮才真实GC释放276B，但错过任务已不可挽回，维护VM2332+Action3828=**6160A**，即**多花86A却少完成一个任务**；NONE始终不释放、任务失败。所有世界仍原P2 B20，不重复收费、不越权删除。
- **特别重要：这不是自适应冷却已经学会策略优化。** 两臂只有seed129、单次externally activated有限策略，任务是研究者制定的合成存储artifact；本轮仅实现[完整预冻结协议](./experiments/E001/MAINTENANCE-MATCHED-LIFETIME-UTILITY-PROTOCOL.md)要求的五张事件tape中的两张，**其余3张、至少3 seeds、证书索引的未计费峰值字节审计尚未完成**。现有endpoint证书序列化最终均0B不能冒充peak；策略root大小11,561/11,635/248B虽均事先共同付费安装，尚未纳入长期全生命周期负担。长程综合资源收益和自发维护目标完全未证实。**G0 GO / G1,G2 NO-GO，正式E001未校准/预注册。** 定向2/2不能当全Rust workspace回归。


### 2026-11-24 — 种子依赖问题定位、真实P2规则泛化3/3及独立修订协议下三种子×三时序9/9

- 按上轮[生命周期效用原冻结协议](./experiments/E001/MAINTENANCE-MATCHED-LIFETIME-UTILITY-PROTOCOL.md)继续扩展原单种子2/2实测，新增真实World每tick后受信任引用索引序列化大小高水位（**不是收费的个体存储，也不是OS峰值**），冻结种子129、130、131不改。**首轮跨种子原协议红证据保留**：[CI #45308566833](https://github.com/iFrankStudio/OCEE/actions/runs/45308566833) @62f95ee9仅种子129的2个tape通过，**2/6**；seed130/131四job均在维护实验**开始前**被种子129独有的Len程序hash固定断言拦下，GC/冷却未运行。[第三个“冷却后再释放引用”CI #45308748855](https://github.com/iFrankStudio/OCEE/actions/runs/45308748855) @749943c7同样仅seed129通过**1/3**、其余二seed死于相同前置hash断言。两个失败工作流保留，不以修订版本替代原失败。
- **独立受控诊断不是研究者更换P2程序**：[原生P2基线诊断 #45309166319](https://github.com/iFrankStudio/OCEE/actions/runs/45309166319) @2df4827b **3/3全部成功**。同一原真实S29/P2 VM根根据公开两样例自行发布seed129`Len(0)`、seed130`XorFold(0)`、seed131`ByteAt(0,1)`（指令寄存器1实际为0，即第一字节）。三个VM都真实发布一份可内容寻址canonical Program、REGISTRY版本1、原真实隐藏样本预测分别**5/44/34**与独立隐藏oracle吻合、P2服务B**20**、完整snapshot一致。原来的Len断言不是多种子P2成功标准：seed130环境正需要seed129曾视为“可丢弃”的XOR程序，固化相同GC候选在跨种子上会错误地选择活工具。
- 因而**先单独冻结**[种子感知的真实未引用候选v2协议](./experiments/E001/DEV-S29-MATCHED-SEEDED-ACTUAL-ORPHAN-UTILITY.md) @32084f41，原基线test/原预注册和原两失败runs均不“改成成功”。v2在P2真正完成后仍只使用固定原三个已安装候选，跳过真实P2已安装的重复immutable程序，从三候选中按预定规则排除seed自己的真实注册工具，再选**物理字节长度最小、hash字典序**的候选；研究者在**丢弃的fork**用真付费目录/解除pin/Index/GC验证仅该目标确实安全可回收，绝不把目标hash放进VM根。三种seed原始恢复根不变，三条策略根均事先安装并各分支真付费切换，研究者对相同时间的64B pin CAS与280B合成有用任务，在每个seed三个policy分支完全匹配；每个世界都真实P2 B20、账本与snapshot重放一致。
- **[独立v2原生Actions #45309723967](https://github.com/iFrankStudio/OCEE/actions/runs/45309723967) @92ad1693d87c，9个独立Ubuntu Rust job首次全部completed/success，**9/9**，每个job在一枚seed×tape中运行ALWAYS/COOLDOWN/NONE三个真正world分支。seed129选XOR旧版`f0b263...` 276B，seed130选`6820d121...` 279B，seed131选XOR`f0b263...` 276B；它们不是所有种子都硬写同一个hash。完整实验具体费用与event-tape hash见独立v2协议。
- **持续无回收机会ALL_PINNED（按同快照同外部时刻）**：seed129 ALWAYS维护**9611A** / COOLDOWN **6599A**（少**3012A**）；seed130/131 ALWAYS**9585A** / COOLDOWN**6582A**（各少**3003A**）。两者任务**均未完成**、没有任何GC成功；NONE维护2A、任务也失败。COOLDOWN对比ALWAYS少1个完整索引（3→2），这并不是改善任务完成数。
- **释放发生在第二轮冷却前的逆境RELEASE_BEFORE_SECOND**：seed129 ALWAYS维护6074A、完成真实280B任务，COOLDOWN维护**6160A**、任务Quota拒绝（+86A且**失去一项按时任务**）；seed130 **6057A/6143A**、seed131 **5969A/6055A**，两组同样+86A并同样失去按时任务。两种维护策略最终都经真实GC回收各自276/279B，但冷却是在截止以后才完成，不能后补计成功；NONE任务也失败且不回收。
- **释放发生在第二轮冷却之后的RELEASE_AFTER_COOLDOWN**：seed129 ALWAYS维护**9350A** / COOLDOWN**6161A**（少3189A）；seed130 **9324A/6144A**、seed131 **9236A/6056A**（均少3180A）。同一真正已付费的第二轮记忆b1→b0 CAS之后，研究者才在固定第140步解除指定pin，三个seed下**两种维护策略都在task第205步前真回收并成功提交280B任务**，NONE未维护且任务失败。该证据不能解读为个体“预测”了发布引用的时刻。
- **原无证书内存峰值的缺口部分关闭**：seed129完整Index实际**post-tick可序列化高水位3382B**，seed130/131**3155B**，而终态证书常因后续真实写入失效、序列化0B；NONE从头到尾0B。全部属于内核可信证书、**当前未向个体存储Quota计费**，不得把存储回收276/279B讲成全系统净存储改善。策略程序自身字节数11,561/11,635/248B已经作为实际世界对象共同付费安装，但尚未摊销为长期收益。
- 上述成功为**独立定义的v2测试协议下“三种子×三张研究者设计的时序”**，不是原固定工具哈希方案跨seed9/9，也不是预冻结5tape×3seed的完全实现；尤其多来源/在途消息保护与无任何可回收版本的另一独立tape未在本轮进行。没有开放式演化、内生目标或自主调整冷却时长的证据，不能从3个seed和一个合成280B任务外推普适性能。**G0 GO，G1/G2 NO-GO；E001正式校准/预注册尚未完成**。仅定向原生Rust，不声称本轮全workspace cargo test成功。

### 2026-11-24 — S29 配对补充两类环境，原生6/6
[补充协议与实测](./experiments/E001/DEV-S29-MATCHED-TRANSPORT-AND-PRUNED-INVENTORY.md)，[CI #45312329768](https://github.com/iFrankStudio/OCEE/actions/runs/45312329768) @c49ce017，6/6 independent native Rust success，日志逐项检查，无红例。三seed真实P2 B20、三策略配对与snapshot/audit复演。
- MIXED：同一个体两普通64B对象引用，研究者在共同初态设置delay95，固定解除本地pin并真SEND64B。ALWAYS第二轮真证书含transport_refs且目标GC Conflict，第一项280B任务三策略均Quota；网络引用真正消失后两维护策略第三轮回收276/279/276B、第二项任务均Ok，NONE两项失败。维护A（ALWAYS/COOL）129=9356/6164，130=9330/6146，131=9242/6058，省3192/3184/3184A；外部15A/C64，任务成功再20A，无额外B。可信index序列化峰3487/3260/3260B未计个体Quota。
- PRUNED：真实前置清理834/558/555B、准备A1337/1315/1315，剩余各9个版本在独立丢弃fork逐个真GC验证Conflict。容量按实际used+195重设，自然epoch grant；所有任务Quota，无新增GC。维护A 9546/6556、9543/6553、9543/6553，均省2990A，index峰2703/2703/2702B未收费。不能据此声称原容量不变时前置清理无效。
- 与独立v2的9/9合计15组（五类时序×三seed），并非失败v1被回写成通过。合成任务和外部激活、固定冷却规则仍是研究者提供；无自主策略学习、跨多epoch生命效用或开放式演化证据。**G0 GO / G1,G2 NO-GO**，正式E001尚未校准/预注册。下一研究应转向付费经验对后续维护选择的实际因果影响，而非继续堆叠固定GC测试。

### 2026-11-24 — 五类配对证据汇总与下一项自有任务反馈试点
- 汇总独立修订v2的9组和补充6组原生成功案例（均为不同seed×人为时序，非统计抽样）：ALWAYS累计维护131351A，COOLDOWN累计94512A，少36839A（28.05%），NONE累计30A。每策略实际18个外部合成存储任务尝试，按时成功分别9/6/0；COOLDOWN额外丢失3项均来自提前解绑逆境。汇总不提供真实生态概率，不含外部费用、研究者安装及已清理目录前置成本，不能将A和存储字节合并为单一效用。
- 下一项[自有任务Quota反馈试点](./experiments/E001/DEV-S29-TASK-QUOTA-OVERRIDE.md)先冻结 @0707baf4、后实现 @f2f680b4、触发[定向原生CI #45318054188](https://github.com/iFrankStudio/OCEE/actions/runs/45318054188) @716a5109。两策略同一真实付费b1负反馈初态，VM自身尝试同一280B合成写任务，仅真实Quota触发读取记忆；固定冷却与Quota覆盖分支对照，分别RELEASED/PINNED/SPACE三臂（seed129）。成功GC后仍须真实任务重试Ok才能返回成功。**CI尚未验收，不能当作通过。** 下一次从此run真实日志继续；固定实验目标、外部激活和研究者编写的策略仍不构成自主学习。G0 GO / G1,G2 NO-GO；E001正式校准/预注册未完成。

### 2026-11-24 — 自身任务Quota反馈闭环，原生3/3
[协议与实测](./experiments/E001/DEV-S29-TASK-QUOTA-OVERRIDE.md)，[CI #45318054188](https://github.com/iFrankStudio/OCEE/actions/runs/45318054188) @716a5109：3独立native Rust作业均1 passed/0 failed，实际日志逐项核查。seed129真实P2 B20，先真实付费失败扫描形成b1/v0，后两预装策略从共同快照等价激活。VM自身真实Write 280B，不是研究者代写。
- RELEASED：固定冷却首写step4099 Quota/0A，非任务费用138A，b0/v1，未完成。Quota覆盖首写Quota后读取真实记忆、资源门控、真目录/Index、3 Conflict后真实GC276B，step4108同一VM再写Ok/20A并完成任务；VM1016+非任务动作2332=3348A，b1/v0残留。比固定多3210A非任务费用换来一项完成任务；index序列化峰3688B未计Quota。
- PINNED：固定138A/无Index/任务失败；覆盖3747A/1Index/8Conflict/0B/任务失败，额外3609A无效；b1/v1，index峰3848B。SPACE：两策略第一次即Ok/20A，VM41A，无维护和记忆变更，b1/v0。所有版本安全、注册工具正确、全audit/snapshot/峰值复演一致、B20未重复。
- 该覆盖规则在合法b1和b0下均进入资源门控，本质是Quota门控重试，尚非根据历史学习的策略；成功后保留旧失败记忆是明确缺口。下一步研究真实自身任务历史的付费更新，归一化未来物理状态后比较同一政策是否因历史不同做不同选择，并设忽略历史的对照。不把预设目标与规则描述为自发学习。G0 GO / G1,G2 NO-GO，正式E001未校准/预注册；仅定向原生回归。

### 2026-11-24 — 自有任务真实经验跨后续决策的因果试点（待验收）
- 先冻结[独立经验因果协议](./experiments/E001/DEV-S29-EARNED-TASK-HISTORY-CAUSAL-TRANSFER.md) @347c76ce，再实现 @83c34d79、专项CI [#45318793560](https://github.com/iFrankStudio/OCEE/actions/runs/45318793560) @ac986f79。seed129真实P2、同一付费安装三新根；同训练根真实280B任务先Quota，成功支真GC+重试Ok后由VM真付费创建b0/v0；失败支真耗尽搜索创建b1/v0。没有研究者写记忆。
- 两训练历史均通过付费合法操作归一化旧任务对象（空/v1）、被清理版本实际重新安装、同pin CAS v2、同容量used+195、自然epoch grant；断言当前所有对象内容和版本除记忆同长度同版本的不同字节外相等，节点资源、mailbox、pending、step、库存相等。随后同一probe根对两真实历史完成新280B任务，另设忽略历史的quota覆盖根；RELEASED/PINNED两环境，各四probe分支、90tick horizon，完整重放与费用账本。若环境改变时旧记忆导致错误跳过，保留反例。仍为研究者编写二元反馈策略，并非策略自发学习。
- **本试点只已提交与触发，尚未验收。** 继续时先查该run真实日志和最新HEAD，不预判通过。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。

### 2026-11-24 — 真实任务恢复后的负反馈修订（待验收）
- 在历史因果试点#45318793560尚运行时，独立冻结[修订协议](./experiments/E001/DEV-S29-RECOVERY-MEMORY-REVISION.md) @5cd42ce8，后实现 @2268f8fa，触发[定向原生CI #45319202821](https://github.com/iFrankStudio/OCEE/actions/runs/45319202821) @9681065a。真实seed129/P2 B20、共同付费b1/v0失败经验；同一280B任务、实际Quota后维护并重试。原STALE覆盖根与新REVISE根对照，仅REVISE在真实重试Ok后付费读既有记忆meta、校验b0/b1、按真实版本CAS b0。任务已成功则CAS失败不能倒算任务失败；二者分别记账。
- RELEASED/PINNED/STALE_CAS三臂，第三臂按真实成功后的meta读取回执插入研究者b1/v0→b1/v1付费CAS，要求VM旧版b0 CAS实际Conflict、不覆盖新记忆、不重复写且已成功任务仍保留；单独记录外部A、任务A、VM和非任务动作A、索引序列化峰、完整审计与snapshot复演。没有修改旧已通过试验或正在运行的因果试点。新试验尚未验收，不宣称通过。G0 GO/G1,G2 NO-GO，正式E001尚未校准/预注册。

### 2026-11-24 — 真实历史因果2/2与恢复后记忆修订3/3验收
- [历史因果原生2/2](https://github.com/iFrankStudio/OCEE/actions/runs/45318793560) @ac986f79；[完整协议与实测](./experiments/E001/DEV-S29-EARNED-TASK-HISTORY-CAUSAL-TRANSFER.md)。真实seed129/P2 B20；同训练根实际任务Quota后，成功历史GC276B并step3085重试Ok/20A、step3086真写b0/v0；失败历史8次Conflict/0B、step3090真写b1/v0。合法付费归一化28/12A，实际对象map（除1字节记忆）、节点资源、step、库存、队列相等，同probe根等价激活。RELEASED conditioned成功历史完成任务3594A，失败历史跳过失败137A；blind两历史均完成3594/3590A。PINNED conditioned成功历史失败3994A、失败历史跳过失败137A；blind均失败3994/3990A。上述为VM+非任务动作A；task成功另20A。正负训练与全部probe精确replay，所有版本安全。真实经验确实影响预设条件策略，但负历史面对改变环境也会损失任务，不是自发学习。尤其b0在skip后也能出现，不能把冷却耗尽错误解释成成功经验。
- [恢复修订原生3/3](https://github.com/iFrankStudio/OCEE/actions/runs/45319202821) @9681065a；[完整协议与实测](./experiments/E001/DEV-S29-RECOVERY-MEMORY-REVISION.md)。RELEASED两策略真Quota→GC276B→step4108 Ok/20A；STALE保留b1/v0、3379A；REVISE step4110真CAS b0/v1/3A、3415A（净+36A，根大小与索引成本不同，不是纯CAS费）。PINNED均失败/8Conflict/0B，STALE3778A、REVISE3747A，b1/v1。STALE_CAS实际研究者step4110付费3A写b1/v1，VM step4111旧b0 CAS真Conflict/0A，未覆盖、无重复写，任务保留且VM返回成功；non-task3412A不含外部3A。全snapshot/audit/峰值复演，B20不重复。index峰3694/3854B未计Quota。
- 两研究首次均通过，无红例，不等同全workspace回归。**下一项：把结果记忆与冷却状态分开，验证同一持续活动VM跨连续任务实际更新并应用，不把冷却清零当作成功。** 仍为研究者预设任务与策略，不宣称自发学习/演化。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。

### 2026-11-24 — 同一活动根连续任务、真实结果与重试资格分离（待验收）
- [新冻结协议](./experiments/E001/DEV-S29-CONTINUOUS-OUTCOME-AND-COOLDOWN.md) @2dd6c1f2，源 @8a0e9a1e，触发[原生CI #45320513669](https://github.com/iFrankStudio/OCEE/actions/runs/45320513669) @2066d50f，seed129真实P2 B20。旧b0既可能真正恢复又可能单纯冷却结束，新1字节三态：1=失败且待跳过、2=上次失败但已消耗冷却、0=真正恢复成功；仅真实GC后任务retry Ok才可正反馈，直接任务Ok不冒称维护成功。
- 单一付费安装活动根一次真实激活，CIL bounded three-slot loop、动态任务路径0/1/2、每项280B，真实付费Observe40次有限等待；全程同continuation，无研究者替它提交任务或写记忆，固定start+25唯一外部64B pin CAS（release/retain），190tick horizon。期望真实1/v0→2/v1→0/v2（release），或1/v0→2/v1→1/v2（pinned），先两项Quota，第三项可能真实GC后retry成功；记录真实task/index/GC/记忆时序、VM/action/external A、root字节和storage/index峰、完整snapshot/audit重放。不是长期连续生存、内生目标或策略学习。
- 新CI尚未验收；后续先查实时HEAD及两臂实际日志，保留失败。G0 GO/G1,G2 NO-GO，正式E001尚未校准/预注册。

### 2026-11-24 — 同一活动根连续三任务原生2/2验收
- [协议/实测](./experiments/E001/DEV-S29-CONTINUOUS-OUTCOME-AND-COOLDOWN.md)，[CI #45320513669](https://github.com/iFrankStudio/OCEE/actions/runs/45320513669) @2066d50f，2/2 success、原生每臂1 passed/0 failed。共同seed129真实P2 B20，root def0efb4…/19588B，一次真实外部激活，start3075/A11993。首任务Quota3075、Index3079、b1/v0@3089，固定研究者pin CAS3100/6A；第二任务Quota3132、b2/v1@3134（仍为失败历史），第三任务Quota3176、Index3180。RELEASED真实GC276B@3184、重试Ok@3185/20A、b0/v2@3187；PINNED无GC、b1/v2@3190。三任务成功数1/0，非任务A7166/7487，VM2879/3206，世界4313/4287（含任务/外部），物理峰147935/147931B，未计费index序列化峰均3618B；安装1233A单列。全程单根continuation、精确audit/snapshot重放、B20无重复，未宣称自发任务/自主策略发明或长期生命。无本轮全workspace结论。
- 另先冻结[真实注册工具连续计算效用协议](./experiments/E001/DEV-S29-CONTINUOUS-REGISTERED-TOOL-UTILITY.md) @ba6518a7，再实现 @c59ed138，触发[新CI #45320955049](https://github.com/iFrankStudio/OCEE/actions/runs/45320955049) @1e595f3e，三seed129/130/131×RELEASED/PINNED。任务不再仅写固定字节：每项由同一VM实际付费Read REGISTRY、Exec真实先前P2选择的工具、由实际输出构造280B（1B结果+279B合成padding），重试重新读取及执行，研究端逐实际EXEC与Write独立hidden_transform核验，正确计算和存储提交分开计数。候选目标与注册工具hash不编码进根。保持固定事件时序与安全门，6组尚未验收。G0 GO/G1,G2 NO-GO，正式E001未校准/预注册。

### 2026-11-24 — 真实注册工具连续计算与维护，原生6/6
- [协议与完整实测](./experiments/E001/DEV-S29-CONTINUOUS-REGISTERED-TOOL-UTILITY.md)，[CI #45320955049](https://github.com/iFrankStudio/OCEE/actions/runs/45320955049) @1e595f3e，6独立原生job全success，逐日志验收。三真实P2种子同根72f296de…/24252B（额外安装1524A），真实读取各自注册工具、实际Exec新输入，129 Len输出3/4/5、130 XorFold31/7/25、131 ByteAt first7/8/9，合计21次实际Exec含3重试全部正确。只在3个RELEASED臂第三任务成功真实存储（各20A），PINNED均失败；18个不同任务共3完成，不把正确计算等同提交成功。实际目标GC276/279/276B，注册工具与其余所有版本保留，三态记忆1→2→0或1，均2Index。RELEASED VM3367/3371/3279A、world4333/4319/4316A；PINNED VM3572/3575/3572A、world4302/4287/4285A，外部CAS6A均相同。执行及注册表费用单列见协议。index未计费序列化峰3616/3389/3389B；单根、完整精确复演、B20不重复。根没有目标或已注册工具hash，实际结果1B+研究者padding279B；输入和间隔仍由根预先规定。下一步移除固定输入与固定任务轮次，读取普通世界发布数据并决定实际任务处理；不宣称自主目标或开放演化。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。无全workspace结论。

### 2026-11-24 — 公共任务出现驱动的有界调度（待验收）
- [冻结协议](./experiments/E001/DEV-S29-PUBLIC-OFFER-DRIVEN-TASKS.md) @36857f67、实现 @d31a59ca、[CI #45324803189](https://github.com/iFrankStudio/OCEE/actions/runs/45324803189) @ae1753ce，seed129两tape ARRIVALS / DUPLICATE_ONLY。使用现有ACL公开对象/public/E001/transform（研究者模拟world发布，owner0，空examples、单字节ID和真实输入）；不添加内核能力、根不含具体输入或发布时间，移除40Observe固定任务间隔。VM真付费轮询，保留last attempted ID与原输入的continuation，识别不同ID、动态hex ID产物路径、读取实际P2注册工具并Exec；实际GC后按原ID/input重试。每机会32 poll、总96、最多3不同连续任务；不宣称任意重排ID全局去重。
- 两tape start+0发布a，+22实际付费释放pin，+28/+48发布新b/c或重复a（公共对象版本改变）；固定+150终点。公共发布是明确的研究者环境夹具直接更新公共对象且保守失效索引，非个体权限或生产事件API，记录预先schedule hash及每次发布state hash，完整重放。预期真实新任务可驱动后续冷却消耗与恢复，重复发布不得重复计算或虚构经验。审计独立计算、实际提交、轮询成本、维护、安全性与状态重放。**CI尚未验收**；保留失败，下一轮先实时读取。仍为预设任务解析和有限循环，非内生目标/学习。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。

### 2026-11-24 — 公共任务驱动首轮编译红，原协议重试
- [CI #45324803189](https://github.com/iFrankStudio/OCEE/actions/runs/45324803189) @ae1753ce 两臂0/2，均 E0433 测试schedule hash缺Sha256作用域，尚未执行实验。既有dev dependency sha2不变，仅补局部Digest/Sha256导入 @1703198d；原协议、输入、时序、资源与断言全部不变。触发[原生重试 #45325604541](https://github.com/iFrankStudio/OCEE/actions/runs/45325604541) @a81f560e，尚未验收。保留红例。G0 GO/G1,G2 NO-GO。

### 2026-11-24 — 同ID待完成任务的资源反馈重试（待验收）
- [独立冻结协议](./experiments/E001/DEV-S29-PENDING-OFFER-RESOURCE-RETRY.md) @760f706d、实现 @08f38889、[CI #45325877503](https://github.com/iFrankStudio/OCEE/actions/runs/45325877503) @d82c0af0；在上一原协议重试#45325604541仍运行时启动。seed129真P2、同一付费预装两个根LAST_ID/PENDING，等价激活后固定180tick。初次同a/[44,7,2]真实Quota、真干扫描b1/v0，始终不解绑任何版本；+28环境重复发布原a或同ID不同输入，SPACE/ID_CONFLICT物理capacity+512B，NO_SPACE不增。无actor余额编辑、无研究者任务/记忆写入。
- PENDING同ID先比较实际公开输入与continuation保存输入，真Read自己的结果对象，仅NotFound再付费读/sys/resource-status、真实free>=280才允许原任务重试；已有产物或输入冲突不重复执行。三环境每个与LAST_ID同物理初态对照，预测SPACE仅PENDING正确重试提交（不把直接成功误写成维护正反馈），另两环境均无额外Exec/GC。严格区分轮询、lookup、sensor、Exec、任务费用、安装和实际存储/index峰，完整snapshot/audit与环境发布hash复演。仍仅同ID有限continuation语义，不宣称全局去重或跨重启持久队列。
- **两个新run仍未验收**，后续先读#45325604541和#45325877503实际日志及实时HEAD，保留红例，不改变冻结事件时序/阈值。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。

### 2026-11-24 — 公共任务驱动2/2与同ID资源重试3/3验收
- [公共驱动协议与实测](./experiments/E001/DEV-S29-PUBLIC-OFFER-DRIVEN-TASKS.md)，[重试CI #45325604541](https://github.com/iFrankStudio/OCEE/actions/runs/45325604541) @a81f560e **2/2原生**，首编译红#45324803189保留。seed129同根23f29368…/29283B，安装1839A；start3075，外部发布a/b/c或重复a @3075/3103/3123，解除pin@3097/6A。ARRIVALS真24公开Read、4Exec输出3/4/5/5，任务前三次Quota，真GC276B后3137重试Ok20A，b1→2→0；DUPLICATE_ONLY真33Read但仅1Exec/1Quota/1Index，b1不变，0GC。VM4578/3504A，world4298/2169A（含任务/外部），公开读取48/66A。安全版本、B20、审计/快照/事件重放通过。仅相邻ID去重。
- [同ID重试协议与实测](./experiments/E001/DEV-S29-PENDING-OFFER-RESOURCE-RETRY.md)，[CI #45325877503](https://github.com/iFrankStudio/OCEE/actions/runs/45325877503) @d82c0af0 **3/3原生**（六个配对策略轨迹）。共同付费安装LAST_ID与PENDING根（29283/32089B，安装3853A），相同start3075/A11993、首写3078 Quota、真实b1/v0@3092。SPACE +512B后PENDING真读NotFound3104、free706@3105（前194）、Exec3107、写Ok3108/20A，旧策略放弃；其后32次产物读取Ok/6A但不重复执行。NO_SPACE均不重试，ID_CONFLICT变更输入均拒绝额外执行。旧策略非任务A均6174，新策略SPACE9830/NO_SPACE9394/ID_CONFLICT6726，额外3656/3220/552A；无任何GC、b1/v0真实失败维护记忆不改，所有版本与B20保持、精确重放。index峰3852B未计费，成功产物物理峰190059B，其余189779B。
- **明确下一突破口**：状态识别与轮询代价过大；产物仅路径含ID，未持久绑定输入，last-ID仅在当前continuation有效。先建立真实提交的内容绑定收据，验证非相邻重复ID与重启后不再执行已完成任务、不同输入同ID拒绝；再利用实际成功/读取收据在continuation缓存，避免重复查已完成对象。不得从本实验声称全局去重/一般队列或自发目标。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册，无本轮全workspace结论。

### 2026-11-24 — 内容绑定持久任务收据与连续状态缓存（待验收）
- [独立冻结协议](./experiments/E001/DEV-S29-CONTENT-BOUND-OFFER-RECEIPTS.md) @bf26bd85、源码 @cbafcd06、[CI #45331711663](https://github.com/iFrankStudio/OCEE/actions/runs/45331711663) @e0562933。seed129真实P2 B20；同一物理库存共同付费装VERIFY/CACHE根，180tick三臂SPACE、REORDER、ID_CONFLICT；两根都将实际输出1B+输入SHA256 32B+247B合成padding作为280B真实create-CAS产物，ID路径不变。每次新见ID先实际Read产物，只有NotFound才执行；已有产物检查长度/输入摘要，匹配或冲突均不重做/覆盖。0待完成/1真实提交或已核验/2内容冲突；实际Write Ok后状态1，返回值4*实际尝试次数+状态，不等于成功数。CACHE仅在同一continuation已验证相同ID/input时跳过重复查询；VERIFY仍付费验证。缓存仅适用此单writer无外部修改receipt的夹具，不声称一般并发一致性。
- SPACE按原+28空间恢复条件测试相同实际成功、b1/v0不变，冻结预测CACHE成功后少查产物、总非任务A较低。REORDER/ID_CONFLICT初始空闲1200B，+0/+16/+32发布a/b/a（最后a原输入或变化），预期只实际完成a,b，识别再次a为匹配或冲突。自然grant后一次显式研究者同根重启，保留已提交对象且空continuation；新阶段+0/+16/+32发布a/c/a，预期只真正完成c并重新付费验证a。两阶段各+180固定终点，非相邻去重与重启均需实际读取和独立核验原产物、状态码、原生Exec、费用、全精确replay。未改变内核权限。新CI尚未验收，保留任何红例并从实时HEAD继续。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。


### 2026-11-24 — 内容绑定收据的算力耗尽反例与有界轮询独立修订（待验收）
- 原冻结协议 [#45331711663](https://github.com/iFrankStudio/OCEE/actions/runs/45331711663) 0/3，原断言 last_return=None。只读诊断 [#45332565092](https://github.com/iFrankStudio/OCEE/actions/runs/45332565092) @a5e8c889 同为0/3，均仅运行VERIFY首阶段，CACHE未到达。初始11993A；SPACE终42A、102次Gas、VM9041/world2910A，27公开读/27收据读、真实2次Exec/Write、1索引；REORDER/ID_CONFLICT终8A、95次Gas、VM11633/world352A，40公开读/39收据读、2次真实成功写入。VM未完成，不得将局部写入冒称协议通过。反复核验280B收据每对读约306A。
- 冻结独立[有界轮询预算协议](./experiments/E001/DEV-S29-BOUNDED-RECEIPT-POLL-BUDGET.md) @6a1c7348，源码/工作流 @edb9793a， [原生CI #45334665847](https://github.com/iFrankStudio/OCEE/actions/runs/45334665847) 运行中。v2仅将两策略轮询32/96降至20/60，180tick、原自然A grant、事件时序、数据、权限与所有验收判据不变；三臂配对。另独立运行原32/96 CACHE-only SPACE，同原两根付费安装、同单臂断言，不拿未完成VERIFY作成功对照。保留所有红例，不能声称20最优、缓存一般并发安全或个体自主学习。后续优先读取新run真实日志和最新HEAD。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 有界轮询SPACE初步配对成功与通用局部观察实验（部分待验收）
- [有界轮询CI #45334665847](https://github.com/iFrankStudio/OCEE/actions/runs/45334665847) @edb9793a，SPACE job 138243808799 已原生通过，其他3 job仍运行，不能冒称4/4。共同base f4068a45…，11993A/start4099，两策略均实际Quota@4103、Ok/20A@4130、2Exec、b1/v0、terminal9，原安全与精确复演判据通过。VERIFY真实20次成功收据读/120A，CACHE 0次/0A（均4次NotFound），公开读24次/48A相同；VM8237/3746A，world2886/2761A，非任务A11103/6487，节省4616A/41.57%。两根37106/37461B，共同付费安装4678A，物理峰203254B，index未计费峰3852B，B20不重算。只适用该单writer固定tape和20/60上限。
- 独立[通用付费自身对象前缀观察协议](./experiments/E001/DEV-S29-PAID-OWN-PREFIX-OBSERVATION.md) @cce68dd7 先冻结，源码 @b1322980、[CI #45334944941](https://github.com/iFrankStudio/OCEE/actions/runs/45334944941) 运行中。新增既有Read路径 /sys/self-prefix/<n>/<relative>，canonical 1..256、自有ACL，返回真实物理长度LE4与实际前缀，收费2+ceil(payload/64)；无新VM原语、无收据oracle、无免费hash。三臂用原32/96与原自然供给，读取33B实际前缀+4B长度，由VM检查真实280B长度和SHA256；实际完整产物、真实重复ID/重启、费用、原判据仍保留。独立内核契约测试+三原生实验job。待实际结果；新能力是研究者提供，不宣称内生发明或开放式演化。继续先核查两个CI及实时HEAD。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 持久收据与低成本局部感知原生8/8验收
- [有界轮询#45334665847](https://github.com/iFrankStudio/OCEE/actions/runs/45334665847) @edb9793a 全4 job成功。SPACE已记录；REORDER与ID_CONFLICT两阶段VERIFY/CACHE非任务A8550/3150、8923/3445，真实成功收据读26/1、28/2，首阶段仅a,b成功写，重启后仅c成功写，终态状态码9/5或10/6。原上限32/96独立CACHE SPACE也成功（7387A，0成功收据读，原真实Quota→Ok），不抹去原VERIFY红例。
- [局部读取#45334944941](https://github.com/iFrankStudio/OCEE/actions/runs/45334944941) @b1322980 全4 job成功，原32/96上限不变；内核契约真实280B/6A vs 37B/3A，权限/边界/低A/replay检查通过。SPACE VERIFY/CACHE非任务10664/7404A，成功读32/0，同样真实完成a；REORDER/ID_CONFLICT第一阶段7324/3925A，第二阶段7425/4089A，实际成功收据读38/1和40/2，真实正确产物、同ID冲突、跨重启判据均通过。根37666/38021B，共同安装4748A，全部精确复演，B20不重算，物理峰204374/204653/204933B，未计费index峰SPACE3852B。缓存仍限定单writer、不外部修改产物。尚无全workspace回归或内生策略发明证据。下一步应检验真实信息感知成本与延迟/漏任务的取舍，不以固定tape上最省A等同一般最优。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。


### 2026-11-24 — 真实反馈驱动的感知节奏与机会成本（待验收）
- 先冻结[配对感知协议](./experiments/E001/DEV-S29-FEEDBACK-PACED-PERCEPTION.md) @9ec81d2f，源/工作流 @cedaa628，[原生CI #45336375358](https://github.com/iFrankStudio/OCEE/actions/runs/45336375358) 已触发。DENSE复用已通过的prefix CACHE 32/96，PACED仅在VM真实见到相同ID/input且已验证状态1/2时真付费Observe三次再poll，单scope/aggregate改12/36；pending分支不延迟。不新增内核/VM原语，不由host控制个体行动，不称自主学会阈值。
- seed129真实P2 B20、共同付费安装两个root、同1200B空闲、自然A grant、等价激活、120tick。三预冻结tape都+0发布a：STABLE +16发布持续b，预测两者完成a,b且PACED少花非任务A；PULSE +7发布b/+9恢复a，预测PACED漏b而DENSE观测并完成；LATE +40发布持续b，预测DENSE已结束而PACED仍能观测。真实独立计算、内容绑定产物、没有重复执行/写入、正常结束、实际费用、感知与完成时间、安装/峰值、完整snapshot/audit及环境publication hash复演均需验收。比较的是轮询数量与间隔联合策略，不是隔离单因素，也非一般最优。CI尚未验收，继续先读真实日志并保留红例。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。


### 2026-11-24 — 等感知频率的公共数据精确记忆（待验收）
- 在感知节奏#45336375358仍运行时，独立冻结[精确公共payload记忆协议](./experiments/E001/DEV-S29-PUBLIC-PAYLOAD-MEMO.md) @db69c785，源码/工作流 @03a08fe2，[CI #45336719723](https://github.com/iFrankStudio/OCEE/actions/runs/45336719723) 已触发。两策略均复用已通过prefix CACHE 32/96，MEMO只在真实付费公开Read的payload与continuation上一份真实payload字节完全相等且当前收据状态非0时跳过重复字段解析；状态0继续原pending路径，环境数据变化继续完整解析。没有内核权限/VM原语变更，使用已有有界EqBytes及原计费模型，不宣称一般CPU成本。
- 原SPACE/REORDER/ID_CONFLICT三tape、真实seed129/P2、共同付费安装、原自然grant/180tick与所有原有收据/安全/重启/复演判据不变。新增严格配对断言：每阶段两策略实际世界动作序列（step/action/code/payload/world fee，包括空闲步）完全相同，且MEMO非任务A严格更少。避免将减少感知次数带来的机会损失与纯计算节省混淆。两根均为研究者编写，无自主学习或一般并发缓存保证。两个CI尚未验收，继续先核查实时HEAD及实际日志。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 感知节奏3/3验收、精确记忆2/3及资源反馈严格核算修订
- [感知节奏#45336375358](https://github.com/iFrankStudio/OCEE/actions/runs/45336375358) @cedaa628 全3原生通过。共同base dce097d0…，11993A/start4099；DENSE/PACED根38021/39434B、共同安装4858A。STABLE 真实均完成a,b，非任务3810/1845A（节省1965A/51.57%），公开读45/17，Observe0/45，b延迟4/5tick；PULSE DENSE真见b@4106且4110完成，PACED漏b（仅a），非任务3250/1306A；LATE DENSE终4137早于b@4139，PACED真见4140/完成4144，非任务2698/2349A。各原判据、B20、无Gas、完整snapshot/audit与环境hash复演通过。不同任务数不能直接比较单位效率，非一般最优。
- [精确公共记忆#45336719723](https://github.com/iFrankStudio/OCEE/actions/runs/45336719723) @03a08fe2 **2/3原生**。REORDER/ID_CONFLICT两阶段均原严格世界timeline通过，非任务3925→3218、4089→3320A，VM3822→3115、3982→3213，world143/127A完全相同，根38021/41202B（+3181B）。SPACE红，严格raw timeline差异仅真实余额传感（4105/4121/4124/4127）、Observe4118及索引4107（MEMO168750B/2653A vs base171931B/2703A）；动作/时刻/code一致。原失败保留，不宣称3/3。
- 独立冻结[资源核算配对协议](./experiments/E001/DEV-S29-PUBLIC-MEMO-RESOURCE-ACCOUNTING.md) @0b7259b2，源码/工作流 @22eafd69，[CI #45338715681](https://github.com/iFrankStudio/OCEE/actions/runs/45338715681)。SPACE原两根/世界/事件/供给/所有安全和任务判据完全不变；仅新配对验收分别从真实初始余额与累计VM+world费用重建每次读/Observe的A，原字段其余完全相等，索引独立检查真实计费及scan+active root B相等，真实index费用计入净A；仍要求所有其他payload、fee、action、code、step严格相等、精确replay和净A严格下降。待验收，继续读取实际日志；原严格失败不可覆盖。G0 GO/G1,G2 NO-GO；E001正式未校准/预注册。


### 2026-11-24 — 资源核算1/1验收与有限反馈自适应感知（待验收）
- [资源核算#45338715681](https://github.com/iFrankStudio/OCEE/actions/runs/45338715681) @22eafd69 **1/1原生**。SPACE共同base f5969ad7…，11993A/start4099，根38021/41202B，真实Quota4103→Ok4130，2Exec，终态9，4次NotFound，公开读36次/72A，无成功收据读。BASE/MEMO VM4630/4104A，world2849/2799A，非任务7459/6883A（节省576A，7.72%），最终4514/5090A。索引实测171931/168750B，2703/2653A，14版本，scan+active root=209952B均等；传感余额严格重建，其他世界动作时刻/结果完全相等，完整snapshot/audit复演。共同安装4969A，物理峰207910B，未计费index3852B，B20。原严格memo矩阵2/3红例保留，独立修订通过；不宣称原3/3。
- [有限反馈自适应感知协议](./experiments/E001/DEV-S29-ADAPTIVE-PERCEPTION-BACKOFF.md) @9f86656，源码/工作流 @a3e54ea，[CI #45342221229](https://github.com/iFrankStudio/OCEE/actions/runs/45342221229)。同物理付费装DENSE/PACED/ADAPT三个root，真实seed129/P2、原自然供给、1200B空闲、120tick。ADAPT在真实fresh receipt lookup清零有界重复计数，前两次确认相同输入/ID快速读，第三次及以后以3次真实付费Observe延迟再读，12/36上限，pending不延迟；没有host动作选择/内核新能力。原STABLE/PULSE/LATE与新SHIFTED_PULSE（+24 b/+26 a）共四tape。预测ADAPT前三组都能完成2任务但shifted漏b，而DENSE/PACED在shifted均完成，明确非支配反例。真实任务、费用、时序、安全、返回、完整复演均需验收，若失败保留原预测。固定计数规则由研究者给定，非自主学习、持久策略经验或开放演化。G0 GO/G1,G2 NO-GO；正式E001尚未校准/预注册。


### 2026-11-24 — 自适应退避4/4验收与跨重启持久经验对照（待验收）
- [自适应感知#45342221229](https://github.com/iFrankStudio/OCEE/actions/runs/45342221229) @a3e54ea **4/4原生**，12条轨迹。DENSE/PACED/ADAPT根38021/39434/42510B，common base dbfbc330…，共同安装7523A，start4099/A11993。STABLE实际完成2/2/2，非任务3810/1845/2043A；PULSE 2/1/2，3250/1306/1886A；LATE 1/2/2，2698/2349/2565A；SHIFTED_PULSE 2/2/1，4525/2119/1332A。ADAPT前三种捕获b、shifted漏b，明确非支配；真实初读与等待轨迹、正确产物、无Gas、原B20、原全部安全及snapshot/audit复演通过。物理峰248715/248995B，不称一般最优或学习规则。
- [跨重启持久经验协议](./experiments/E001/DEV-S29-DURABLE-PERCEPTION-EXPERIENCE.md) @7342ed8，源码/工作流 @ed7e0c4，[CI #45345775386](https://github.com/iFrankStudio/OCEE/actions/runs/45345775386)。两根共同真实付费安装，原P2 seed129/B20/自然A/free1200B，20/60轮询、120tick每阶段。同训练tape a/+7 b/+9 a，真实成功写入累计2次才真实create-only写1B经验；两根都付费读取相同记录，仅USE重启后根据真实Ok及b1走32阈值高频，IGNORE仍2阈值。自然grant后同根等价重启，测试新c/+9 d/+11 c，预测USE额外真实完成d。无研究者写入经验、无内核/VM新权限。真实任务、全费用、marker v0、独立产物验证、完整复演，若失败不移动冻结tape。仍是研究者定义的经验映射而非自行发现阈值/优化目标，不宣称可推断未观察变化。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 持久经验正迁移1/1验收、负迁移与自然无经验对照（待验收）
- [持久经验#45345775386](https://github.com/iFrankStudio/OCEE/actions/runs/45345775386) @ed7e0c4 **1/1原生**，4条两阶段轨迹。IGNORE/USE根50739/51620B，共同安装6415A；训练start4099/A11993，均实际a@4104,b@4110 commit，marker@4183真实create v0 b1/3A，终4185，非任务2542/2602A。自然grant与同根重启start5123/A11993，均实际Read marker Ok/2A；IGNORE仅c@5128、错失d，USE见d@5132/commit5136、无Observe，非任务2132/2748A（额外616A），实际终5204/5159，返回5/9。独立产物、版本保留、无Gas、B20、精确snapshot/audit及环境hash复演通过，物理峰231326B训练、231606/231886B测试，未计费index0。只证明预设经验映射下有因果行为变化与指定环境任务收益，不等于学习规则/一般正迁移。
- [经验迁移边界协议](./experiments/E001/DEV-S29-EXPERIENCE-TRANSFER-LIMITS.md) @55da6bd，源码/工作流 @336e2ba，[CI #45353820725](https://github.com/iFrankStudio/OCEE/actions/runs/45353820725)。复用已验收两根，原种子、自然预算、物理安装、每阶段120tick与全部安全/复演判据不变。NEGATIVE_TRANSFER 同原训练获得真实经验，测试c/+40持续d，预测IGNORE完成两项而USE过早结束漏d；ABSENT_EXPERIENCE 仅a训练自然不足两次成功不写marker，测试原c/+9 d/+11 c，两根真实NotFound、均只完成c，严格世界action timeline等价（VM费用可异）。不由研究者删/造经验，不变根、不预设优化收益，保留全部反例。后续先验收原生结果，再考虑可逆的策略评价；G0 GO/G1,G2 NO-GO，正式E001尚未校准/预注册。


### 2026-11-24 — 经验迁移边界0/2原生反例及独立核算补充（待验收）
- [原迁移边界#45353820725](https://github.com/iFrankStudio/OCEE/actions/runs/45353820725) @336e2ba **0/2**，均编译并实际运行。NEGATIVE_TRANSFER IGNORE训练通过，测试真实c@5128,d@5167成功、非任务3316A、无Gas、完整复演，但+120尚未结束（last_return9不能替代finished），USE未运行。不能宣称负迁移已证实。ABSENT_EXPERIENCE两根均训练仅a、无marker，测试仅c@5128，真实动作时刻/code/fee一致，非任务2115/2175A、最终9858/9798A、同结束5204；原严格timeline失败，逐项比对54个差异均仅Observe返回余额，首次5132余额11403/11394。原红例保留。
- 独立冻结[迁移边界核算协议](./experiments/E001/DEV-S29-EXPERIENCE-TRANSFER-ACCOUNTED.md) @0e9257a，源码/工作流 @f06b869，[CI #45364104020](https://github.com/iFrankStudio/OCEE/actions/runs/45364104020)。NEGATIVE_TRANSFER仅测试horizon120→180，原训练120、事件时序/两根/自然资源/所有任务与安全/正常结束/replay判据不变；ABSENT_EXPERIENCE原120不变，成功Observe逐次从实际初始A减全部累计VM+world费用重建返回余额，费用1、step与其余字段严格相同，终余额独立核验，其他action/code/fee/payload完全相等。既不改root也不人工注入记忆，保留原协议0/2；等待真实新CI。下一步待证据后再推进可逆评价，G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 经验负迁移补充2/2验收与付费撤销经验（待验收）
- [补充#45364104020](https://github.com/iFrankStudio/OCEE/actions/runs/45364104020) @f06b869 **2/2原生**。NEGATIVE_TRANSFER测试180tick，IGNORE完成c@5128,d@5167，真实终5243（正好+120），USE只完成c@5128，终5150早于d@5163；非任务3316/2084A，最终8637/9889A，真实读marker均2A。原120tick失败保留。ABSENT_EXPERIENCE保持120tick，两根训练仅a、无marker，测试仅c@5128、终5204，实际54次Observe余额分别严格重建，其他动作/时刻/fee/payload相等，非任务2115/2175A、最终9858/9798A。两根50739/51620B，共同安装6415A，峰231045–231886B，B20、正确产物、精确复演。经验既可正迁移也可负迁移；无经验不产生策略差异（但VM开销不同）。
- [付费经验撤销协议](./experiments/E001/DEV-S29-DURABLE-EXPERIENCE-REVISION.md) @5eca47e，源码/工作流 @20085dc，[CI #45387874278](https://github.com/iFrankStudio/OCEE/actions/runs/45387874278)。两根均派生原USE，20/60轮询、seed129 P2/B20、共同真实付费安装、free2000B、自然grant、同根等价重启，三阶段180tick。REVISE仅在真实加载marker1且本阶段实际成功提交恰1项时发出CAS0写0，KEEP不撤销；0与缺失区分，后续实际Read0恢复默认自适应，单writer/v0一次性撤销，无重新启用能力。三臂RECOVERY/REVERSAL_COST/RETAIN共18阶段轨迹，分别测试恢复延迟任务、撤销后错失短暂任务、两成功时保留经验。冻结任务tape，无外部经验写入，无对未观测任务的oracle。成功数只是有限代理指标，规则研究者提供，不称自主发明、一般学习或最优。保留红例，待实际CI验收。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 付费经验撤销3/3验收与真实版本双向修订（待验收）
- [经验撤销#45387874278](https://github.com/iFrankStudio/OCEE/actions/runs/45387874278) @20085dc **3/3原生**，18条阶段轨迹。KEEP/REVISE根52531/54283B，base75989d97…，共同安装6693A。训练均真实a@4104,b@4110、marker1/v0@4183/3A、非任务2602A，终4185。RECOVERY/REVERSAL_COST反馈阶段均仅c@5128，KEEP保留1，REVISE实际CAS0写0@5149/3A（v1），非任务2084/2102A、终5150/5151。RECOVERY测试KEEP仅e，REVISE真实额外f@6191，非任务2084/3482A、终6174/6267；REVERSAL_COST测试KEEP完成e,f@6152/6160、REVISE漏f，非任务2751/2211A。RETAIN两根反馈/测试均2项真实提交、无CAS修改、非任务2748/2751A均等。真实marker读取、版本、任务正确性、所有安全、无Gas、B20和精确复演通过；峰235781–236901B。证明有限规则能修订经验，也会错误撤销，不是学习规则或普适收益。
- [双向版本化经验修订协议](./experiments/E001/DEV-S29-REVERSIBLE-EXPERIENCE-CAS.md) @1ac1d06，源码/工作流 @f045d14，[CI #45389246393](https://github.com/iFrankStudio/OCEE/actions/runs/45389246393)。复用现有/sys/self-object/元数据真实bytes+version收费读取，两个root从真实version建立CAS、U32 MAX保留值拒绝修改、真实NotFound才create；不新增内核权限。ONE_WAY和REVERSIBLE都在加载1且一次真实提交时撤销，后者加载0且两次真实提交时重新启用。seed129/P2/B20、共同付费安装、free3000B、20/60预算、五阶段180tick、等价同根重启、固定a..j环境tape。预测双方1/v0→0/v1，REVERSIBLE再1/v2并捕获短暂h，最后错失延迟j再次0/v3；ONE_WAY持续0/v1，漏h但捕获j。逐次真实CAS/版本/费用、任务独立正确性/保留、精确复演等均需验收；无外部经验写入/未观测机会oracle，无新能力权限，无自主发现规则。保留红例，G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 双向经验修订编译失败与纯重复定义修复
- [原双向CAS #45389246393](https://github.com/iFrankStudio/OCEE/actions/runs/45389246393) @f045d14 0/1，rustc E0428：EXPERIENCE_META/repeated_experience_root完全重复定义（7518/7519与7751/7752），未实际执行实验。已确认两个builder文本逐字相同，仅删除尾部重复副本6647字符，保留首个builder及完整冻结测试；调整workflow step名称重触发，源码 @ec7e58c，[CI #45390225834](https://github.com/iFrankStudio/OCEE/actions/runs/45390225834)。未更改策略、事件、资源、判据、预期或世界内核；原编译红保留。先读新CI真实结果，未验收不能将双向修订视为已实现能力。G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 独立观察不可区分性反例（待验收）
- 双向CAS重跑[45390225834](https://github.com/iFrankStudio/OCEE/actions/runs/45390225834) @ec7e58c 当前in_progress / 未验收；原重复定义编译红保留。
- 独立冻结[观察不可区分性协议](./experiments/E001/DEV-S29-OBSERVATION-ALIASING.md) @11368f7，源码/工作流 @23d7779，[CI #45391665473](https://github.com/iFrankStudio/OCEE/actions/runs/45391665473)。仅复用已验收REVISE根（非待验收双向根），seed129/P2/B20、付费安装、free2000B、自然grant、原训练a/+7 b/+9 a实际成功及创建1/v0。随后同一真实重启快照克隆成SILENT（只有c）与LATE（c/+40 d持续）两臂，固定180tick。预测两臂实际动作及全部ActionResult（包括VM/world费、payload）逐项完全相等、都仅成功c且自行CAS0→0/v1、终止早于+40、私有状态与资源账户相等；但外界public发布1/2次、最终公共对象内容/版本和世界摘要不同。分别完整snapshot/audit/publication复演，真实任务正确性、保留、费用、无Gas和B20严格验收。若通过，是单次观察轨迹不可区分的反例，说明成功数不足以识别未观测机会，不等于证明所有学习不可能。无oracle、无root/内核修改。待实测后再研究付费探索与评价，G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 双向经验CAS与观察不可区分性验收、付费延迟探索（待验收）
- [双向CAS重跑#45390225834](https://github.com/iFrankStudio/OCEE/actions/runs/45390225834) @ec7e58c **1/1原生**，10条阶段轨迹。ONE_WAY/REVERSIBLE根58684/59699B，共同安装7416A，base237bc8e2…，各阶段start4099/5123/6147/7171/8195、11993A。均真实创建1/v0@4183，CAS0写0/v1@5149；REVERSIBLE真实读取v1后CAS1写1/v2@6266，再真实读取v2后CAS2写0/v3@8221，各写3A、存在记录原子元数据读3A。阶段任务数ONE_WAY 2/1/2/1/2，REVERSIBLE 2/1/2/2/1，总数均8；非任务分别2617/2130/3502/2168/3406及2617/2130/3516/2708/2067A。REVERSIBLE捕获h@7184而ONE_WAY漏h；最后ONE_WAY捕获j@8239而REVERSIBLE漏j。无Gas/B20/真实版本与费用、正确产物、全部安全和精确复演通过，物理峰247350–249030B。原编译红保留。双向规则并非普适优化或自主发现评价。
- [观察不可区分性#45391665473](https://github.com/iFrankStudio/OCEE/actions/runs/45391665473) @23d7779 **1/1原生**。同训练所得真实restart、root a0d701df…54283B、安装3401A、start5123/A11993，两臂公共发布1/2次，实际均20次Read（5124及5129–5148）、一Exec、一c提交、一次真实撤销、终5151，VM2050/world72/非任务2102A、final9871A、峰183466B。全部ActionResult及动作时刻/私有状态/节点资源完全相同，公共最终版本/内容与世界摘要不同；各自精确复演。明确单轨迹观察混叠，不能从未观察事件推断机会损失。
- [付费延迟探索协议](./experiments/E001/DEV-S29-PAID-DELAYED-EXPLORATION.md) @d6226ca，源码/工作流 @dec1d1d，[CI #45393683463](https://github.com/iFrankStudio/OCEE/actions/runs/45393683463)。基于已验收单向REVISE，PROBE仅加载1且连续重复计数10时插入24个真实付费Observe后原increment；保留20/60上限与原经验评价规则。共同付费安装、seed129/P2/B20/free2000B/自然grant、同根重启、180tick。三臂SILENT仅c（预测同一提交但额外成本）、LATE c/+40持续d（预测探索捕获d且保留经验）、MID_PULSE c/+21 d/+23 c（预测原策略捕获、探索漏失且撤销）。真实费用、安全、版本、正确产物、精确复演等须原生验收；无oracle、未改变内核能力，固定探索规则非学习。保留反例，G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 延迟探索0/3静态验证拒绝与有界循环补充
- [原探索#45393683463](https://github.com/iFrankStudio/OCEE/actions/runs/45393683463) @dec1d1d **0/3**，均正常编译，但PROBE在Program::validate处InvalidProgram("block count")（7913），展开24个Observe/feedback共48块超出既有VM限制；未开始实验轨迹，无行为/收益结论。原红保留，不放宽验证器。
- [独立有界探索协议](./experiments/E001/DEV-S29-PAID-DELAYED-EXPLORATION-BOUNDED.md) @59c4ac3，源码/工作流 @7d51a01，[CI #45394634684](https://github.com/iFrankStudio/OCEE/actions/runs/45394634684)。复用既有RepeatScoped scope99、local24/aggregate72，真实付费Observe与反馈循环完成后原increment；原count10触发/20/60轮询/BASE不变。每机会scope最多一次完整等待，若同scope内新receipt身份出现不能重置等待计数，较原每身份run展开更窄，不称普遍等价修复。冻结原环境tape、seed、预算、180tick、预期、原任务/费用/安全/复演判据。保留原无效根及原测试，新独立workflow。无VM/世界权限更改。G0 GO/G1,G2 NO-GO；待实际CI。


### 2026-11-24 — 有界探索3/3验收与资源感知经验评价（待验收）
- [有界探索#45394634684](https://github.com/iFrankStudio/OCEE/actions/runs/45394634684) @7d51a01 **3/3原生**，12阶段轨迹。BASE/PROBE根54283/55764B，共同付费安装6895A，base76fb2558…，训练均a@4104,b@4110、marker1/v0@4183、非任务2602A，测试start5123/A11993。SILENT均c@5128、真实撤销0/v1，非任务2102/2256A（额外154A=130VM+24world），终5151/5175。LATE BASE仅c且撤销，PROBE额外d@5168（延迟5）保留1/v0，非任务2102/3618A、终5151/5214。MID_PULSE BASE捕获d@5148并保留，PROBE仅c且撤销，非任务3792/2256A、终5171/5175。全实际费用、正确产物、marker版本、B20、无Gas/维护、精确复演通过；峰239014–239574B。原图块数拒绝保留；有限探索有正、负及纯成本反例，非普适收益。
- [资源感知经验评价协议](./experiments/E001/DEV-S29-RESOURCE-AWARE-EXPERIENCE-EVALUATION.md) @bd4cf94，源码/工作流 @b3ff313，[CI #45396685822](https://github.com/iFrankStudio/OCEE/actions/runs/45396685822)。两根均基于已验收PROBE，在实际加载1且本阶段两次真实提交后付费Read /sys/resource-status；COUNT忽略，FLOOR使用真实a_available <9000触发既有CAS0写0，非Ok保留。原创建、单提交撤销、0默认节奏不变，9000研究者定义储备偏好而非学得价值。seed129/P2/B20、共同付费安装、free2000B、自然grant、同根重启、三阶段180tick。RESERVE_LATE预测晚任务两次均捕获、FLOOR在反馈撤销后测试节省非任务A；RESERVE_PULSE预测撤销后漏短暂f；RETAIN_EARLY预测早期低成本任务两组保留。要求逐次实际余额重建、真实资源报告容量/用量、费用2A、全部任务/版本/安全/复演；无新世界权限、外部经验写入或未观测事件oracle，保留新反例。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。


### 2026-11-24 — 已验收探索轨迹的实际成本价值边界（独立离线诊断）
- [价值边界](./experiments/E001/DEV-S29-EXPLORATION-UTILITY-FRONTIER.md)，从#45394634684三个原生job逐条提取6条测试阶段日志，独立核对真实VM+world/起止余额/任务费/非任务费，任务数由真实提交tuple计数。SILENT/LATE/MID_PULSE PROBE-BASE总费+154/+1536/-1556A，任务差0/+1/-1；实际Observe次数24/48/24（LATE两个完整等待）。假设外部分析值V A/提交，净差-154、V-1536、1556-V；等权三tape总任务数相同，BASE平均省134/3 A，1536<V<1556才同时有利于两个非静默tape，V1546时假设静默比例<5/82才有利。该分析不赋予真实奖励、不推断环境分布、未计独立安装/时间/未来记忆代价，非新增科学实验。已提交可复算JSON/Python，实际日志核算通过；当前资源评价#45396685822尚未验收。后续优先研究真实资源回报闭环而非继续手工阈值扩张，需独立冻结经济契约，保持既有实验不变。G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 资源感知经验评价3/3验收与有限任务资源结算（待验收）
- [资源评价#45396685822](https://github.com/iFrankStudio/OCEE/actions/runs/45396685822) @b3ff313 **3/3原生**，18阶段轨迹。COUNT/FLOOR根56906/57893B，共同安装7192A，base fd8afe75…；训练均a,b、marker1/v0、非任务2602A。RESERVE_LATE/RESERVE_PULSE反馈均c,d成功，真实资源读取8330A@5213/2A，FLOOR CAS0写0/v1@5214/3A，非任务3628/3695A。RESERVE_LATE测试两根均e,f，非任务3691/3485A（节省206A，反馈额外67A）；RESERVE_PULSE测试COUNT两项、FLOOR仅e，非任务2921/2211A；RETAIN_EARLY反馈/测试均两项、保留1/v0，实测读9040/9037A，非任务2918/2973及2921/2976A，评价开销55A。注意FLOOR最终余额8980/8977A低于9000是读后VM开销，规则只检查真实观察时点，不保证最终储备。真实余额/容量/用量核算、任务及版本、安全、精确复演、无Gas/B20通过；峰243766–244886B。有限人工资源阈值可改变行为，不是内生价值或普适效率。
- [有限任务托管契约](./experiments/E001/DEV-S29-FINITE-TRANSFORM-ESCROW.md) @025c1cc，源码/工作流 @7b440dc，[CI #45407022797](https://github.com/iFrankStudio/OCEE/actions/runs/45407022797)。独立默认关闭的世界开发机制，可信构造时显式独立有限payer endowment<=4096A，单一不可变公开任务（空examples、单小写ID、1..255B输入）、固定正价，只有真实普通create-only Write成功、精确绑定任务且独立校验正确输出/输入SHA256/填充/version0/owner后才能一次性双账本转账；不依赖EXEC状态、不造奖励、不可由VM配置或补充。实际A credit可由原资源读取感知并消费，审计a_credited零值省略保持旧序列化，epoch正常刷新、无自动续费。新增kernel正/负契约测试及workspace回归，尚未运行结果；环境验证成本暂未建模，不是市场或自维持生态。后续验收后用真实个体试验；G0 GO/G1,G2 NO-GO，正式E001未校准/预注册。


### 2026-11-24 — 有限资源结算专项2/2验收、全量回归阻塞与自主赚取消费（待验收）
- [有限结算#45407022797](https://github.com/iFrankStudio/OCEE/actions/runs/45407022797) @7b440dc 内核专项**2/2成功**：A25、托管150，真实提交费20、credit100→A105/托管50，随后真实资源读取和消费、重复CAS/覆盖零credit、精确复演、epoch刷新A25而托管50不补充。9类错误/失败提交零credit、默认关闭序列化、未支付托管跨epoch保留通过。全量workspace失败（旧S28诊断match未覆盖已有5个维护Action，E0004；非新枚举），未宣称workspace通过。@89b31bf仅增加诊断格式分支（无行为/判据变化），[回归重跑#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) in_progress/待验收。
- [自主赚取消费协议](./experiments/E001/DEV-S29-AUTONOMOUS-EARN-AND-SPEND.md) @66c8f83，源码/工作流 @4e76a44，[CI #45407569736](https://github.com/iFrankStudio/OCEE/actions/runs/45407569736)。独立内核集成pilot，两个未硬编码答案的单字母ID/输入长度、seed129已知Len先验；相同root/任务对比LOW1A/HIGH1000A，托管1000A，先真实安装后epoch16计划资源变更256A，12tick窗。VM真实读取公开任务、动态ID路径、Len+SHA256+canonical receipt、实际Write获得真实资源，随后尝试2048B真实工作对象。预期两组均正确提交并获相应credit，HIGH可完成额外工作且累计费用>257A，LOW因真实Gas不能创建；严格逐tick费前扣除/转账/托管守恒、真实产物/版本/独立验证及精确复演，无激活后研究者写入。已知算法与后续工作由研究者预设，不是自主发现价值/选择消费或自维持生命；待原生CI，G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 自主赚取消费1/1验收、有限生产链（待验收）
- [自主赚取消费#45407569736](https://github.com/iFrankStudio/OCEE/actions/runs/45407569736) @4e76a44 **1/1原生**，四轨迹。相同root82b103c6…7367B、真实安装469A，初始运行256A，两种任务a/b均真实提交@17。LOW各credit1、费用168/171A、余额89/86A、10次Gas、未完成且无工作对象、托管999A；HIGH各credit1000、费用445/448A（提交后295A）、余额811/808A、0 Gas、实际2048B对象、return1、托管0。全逐tick费用先扣/真实转账/独立产物/精确复演通过，存储7711/9759B。已验证收益资助额外工作，算法和消费仍预设，非自主价值/消费选择。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf in_progress/待验收，不得提前视为已通过。
- [有限生产链协议](./experiments/E001/DEV-S29-FINITE-PRODUCTIVE-CHAIN.md) @9d92a1f，源码/工作流 @cc3b27e，[CI #45408841115](https://github.com/iFrankStudio/OCEE/actions/runs/45408841115)。可选sequence扩展2..3唯一ID、总价<=固定托管上限，合法提交后同tick发布下一真实任务、版本递增、私有settled ledger、无续资；旧单任务序列化省略新字段。相同VM动态读取和计算三项任务，正credit反馈才继续；两组初始256A/托管1400A，仅首任务价格1/1000不同，后两项各200，预测LOW仅首项、HIGH三项且后续由赚取A资助。冻结12tick窗及严格费用/真实转账/正确产物/版本/replay；负对照重复ID、超额承诺、错交、不重复领取、跨epoch托管持久。正credit字段为零时省略，当前pilot根未实现通用缺字段处理；仅测试合法已支付路径及真实Gas边界。有限环境需求和预设算法/循环，非持续自维持或自主学习；G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 有限生产链5/5验收、实际成本流动性决策（待验收）
- [有限生产链#45408841115](https://github.com/iFrankStudio/OCEE/actions/runs/45408841115) @cc3b27e **5/5原生**，含原单任务结算2项、原自主赚取消费1项、链负对照1项及生产链1项。相同根792f320d…3500B、真实安装227A、初始256A。LOW只a@17/credit1，读取b@18后9次Gas，实际费用256、最终A1、payer1399、未完成。HIGH实际a/b/c@17/19/21，credit1000/200/200，费用560A，最终1096A、payer0、0 Gas、return3。全部逐tick守恒、正确收据、发布版本、真实转账和精确复演通过。重复ID/超承诺拒绝、错误不推进、旧提交不重复获利、未支付托管跨epoch保留通过。有限给定需求和预设算法，非自主学习或永续生态。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf in_progress/待验收。
- [实际成本流动性决策协议](./experiments/E001/DEV-S29-MEASURED-LIQUIDITY.md) @5642b35，源码/工作流 @cbc8d60，[CI #45409819441](https://github.com/iFrankStudio/OCEE/actions/runs/45409819441)。无世界/VM/托管改动。相同结构两根CONTINUE与ESTIMATE，均初始及每次正credit后实际付费读取resource-status，真实前余额+credit-现余额估算上一观察区间全费用，计算当前余额/估算费用；ESTIMATE商0即正常结束、CONTINUE忽略。真实384A初始grant、原a,b,c价格1/1000,200,200、托管1400、12tick窗、seed129。冻结LOW两组仅a，ESTIMATE无Gas正常return1且剩余更多A；HIGH均三项无Gas。真实每tick账本、sensor字段/区间费用、独立正确产物、版本/复演、安装实际计量。公式和决策规则预设，成本由个体真实活动测得，不能保证未来任务可负担或最优，不是自主价值发现。G0 GO/G1,G2 NO-GO。


### 2026-11-24 — 实测成本流动性决策1/1验收与工作负载反例（待验收）
- [实测成本#45409819441](https://github.com/iFrankStudio/OCEE/actions/runs/45409819441) @cbc8d60 **1/1原生**、四条轨迹。CONTINUE/ESTIMATE根5250/5314B，实际安装337/341A。初始grant384A。LOW均a@18/credit1、sensor@16余额376、@19余额164，实测区间213A、商0；CONTINUE读b@20、7次Gas、未正常结束、累计371A、最终14A；ESTIMATE正常return1、0 Gas、累计259A、最终126A，运行省112A（含额外安装差4A则总省108A）。HIGH两根均a/b/c@18/21/24，credit1400，sensor376/1162/1136/1110A，区间214/226/226A，商5/5/4，累计713A、最终1071A、0 Gas、return3。逐tick真实费用/托管转账/资源报告/独立产物/精确复演通过。成本估计非未来保证。
- [工作负载变化反例协议](./experiments/E001/DEV-S29-MEASURED-LIQUIDITY-LIMITS.md) @5092f10，源码/工作流 @b3a47cf，[CI #45411437080](https://github.com/iFrankStudio/OCEE/actions/runs/45411437080)。复用原两个已验收根，固定INCREASE短输入→255B输入，DECREASE128B输入→短输入，a/b/c价格1/200/200，托管1400，seed129、真实grant网格384/512/640/768/896/1024/1280，12tick，28条独立轨迹。预先冻结存在性预测：至少一个INCREASE商>=1却读b后真实Gas无b结算，至少一个DECREASE相同首测量商0、ESTIMATE正常停止而CONTINUE实际获b正确结算。低预算未完成首测量者原样记录，不删样本；全部真实账本、资源报告、独立收据、精确复演，未改变VM/世界/策略。无拟合或新学习能力，待CI；G0 GO/G1,G2 NO-GO。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf in_progress/待验收；未声称全量通过。


### 2026-11-24 — 工作负载变化反例验收、规模条件预测（待验收）
- [成本变化#45411437080](https://github.com/iFrankStudio/OCEE/actions/runs/45411437080) @b3a47cf **1/1原生**，28轨迹全部守恒、实际正确收据、资源报告、精确复演。INCREASE512/640A：估计213A，余额292/420A，商1，读b后7次Gas且只a结算；INCREASE768/896A：b实际区间497A，余额251/379A，ESTIMATE停于2，CONTINUE完成3。DECREASE640A：估计349A，余额284A，ESTIMATE正常停于1、0 Gas、余额246；CONTINUE完成3、0 Gas、余额193。DECREASE384A：余额28A、商0，但两根仍8 Gas且余额0，未完成停止决策。冻结存在性预测两项均通过。不能将上一实际成本视为未来保证；决策开销及停止能力本身也是资源约束。
- [规模条件预测协议](./experiments/E001/DEV-S29-SIZE-CONDITIONED-LIQUIDITY.md) @6514653，源码/工作流 @ed7898e，[CI #45412479690](https://github.com/iFrankStudio/OCEE/actions/runs/45412479690)。两根均先真实付费读取下一任务，携带上一实测区间成本C、输入长度L与资源读数A，计算floor(C*(128+N)/(128+L))，LAST选原C，SCALE选规模条件估计。128是研究者平滑先验，非训练参数；使用既有U32运算及9轮有界二进制乘法，不增加内核/VM能力。模型成本可能明显增加；按前次sensor余额比较完整预测区间，非免费当前余额。首项不预测、三项有界，同原INCREASE/DECREASE及7档grant，固定15tick窗内28轨迹。冻结至少一个INCREASE避免无效Gas且正常结束、至少一个DECREASE恢复任务且无Gas，记录所有损失；无调参、保留红。真实付费、正确结算与精确复演，待CI。G0 GO/G1,G2 NO-GO。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf in_progress/待验收，不是最新HEAD全量验收。


### 2026-11-24 — 规模条件预测完整假设未通过、低开销加法预测（待验收）
- [规模条件#45412479690](https://github.com/iFrankStudio/OCEE/actions/runs/45412479690) @ed7898e **0/1**，28轨迹全部执行且逐tick账本、真实sensor、正确产物、精确复演检查通过；最后预设存在性断言 recovered=[] 失败，原红保留。两根8459B、实际安装537A。INCREASE768：LAST只a、10 Gas、费用751/最终18A；SCALE只a、正常return1、0 Gas、费用704/最终65A，avoided=[768]。DECREASE640：LAST正常停1/0 Gas/最终57A，SCALE尝试b/10 Gas/最终2A，无恢复产出；INCREASE896：LAST停2/0 Gas/最终48A，SCALE尝试c/7 Gas/最终16A。INCREASE1024 SCALE三项/233A vs LAST两项/176A，但并非预设DECREASE恢复判据。lost=[]仅任务数、不代表无Gas或资源退化。实际短任务后续区间330A vs前版226A，增加104A为付费观察/模型/控制等联合变化，不孤立归因于乘法。长任务区间601A vs前版497A。模型预测成本本身显著改变可负担性；不得称已验收。
- [低开销加法模型协议](./experiments/E001/DEV-S29-ADDITIVE-LIQUIDITY.md) @8ea1b14，源码/工作流 @f436480，[CI #45413439198](https://github.com/iFrankStudio/OCEE/actions/runs/45413439198)。独立继承同一真实付费下一任务读取、上一成本C/长度L/新长度N，删除9轮乘法，用C+N-L（非零L下显式下溢guard、零估计停），两根均同样计算，ADD选修正估计，LAST选C。1A/字节为研究者预设先验，非拟合/学习；不改变世界/VM/托管，固定原两tape、7档grant、price1/200/200、endowment1400、15tick、28条轨迹及两个原存在性判据，原红与所有实际费用、Gas/损失、产物和复演保留。尚未验收，G0 GO/G1,G2 NO-GO。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf in_progress/待验收，不代表最新HEAD全量验收。


### 2026-11-24 — 低开销加法预测验收、双样本在线系数选择（待验收）
- [加法预测#45413439198](https://github.com/iFrankStudio/OCEE/actions/runs/45413439198) @f436480 **1/1原生**，28条轨迹，avoided=[640], recovered=[640], lost=[]（任务数）。两根7386B/实际安装470A。INCREASE640 LAST一项/10 Gas/费用639/最终2A，ADD一项/正常return1/0 Gas/费用613/最终28A；INCREASE896/1024 ADD三项/0 Gas/最终287/415A，LAST两项/0 Gas/最终230/358A。DECREASE640 首段352A、余额279A，LAST正常停一项/148A，ADD实际三项/166A，均0 Gas；后续短区间239A（此前比例330A、未检查下一任务226A），长区间510A。全部真实账本、sensor、正确收据及精确复演通过。INCREASE384/512及DECREASE384仍有Gas，非普适安全/收益，固定1A/字节非学习。
- [双样本在线系数选择](./experiments/E001/DEV-S29-TWO-SAMPLE-COST-FIT.md) @fdd2502，源码/工作流 @fe9d000，[CI #45415180427](https://github.com/iFrankStudio/OCEE/actions/runs/45415180427)。两根FIXED/FIT从已验收ADD派生，均携带前次真实成本/长度和候选系数；初始1，第二次实测后若成本增量>=长度增量+其一半（向下取整）则选2，否则1。仅测试训练长度增加的fixture，第三项真实付费读取后FIXED用1/FIT用所选系数，双方实际计算同类候选长度、带下溢guard。固定密集字节255/稀疏字节7的128B与255B后续任务、首3B、9档grant768..1792、seed129、price1/200/200、endowment1400、15tick、36轨迹。冻结主验收：第三任务读取时实际VM寄存器96与独立真实前两区间拟合结果一致、两根测量/所选系数相同、跨tape至少观察系数1及2，报告实际结果及开销，无预设方向性收益或调参。候选类和拟合规则仍由研究者预设，仅单episode在线参数选择，未实现持久/开放式模型学习；G0 GO/G1,G2 NO-GO。
- [全量回归#45407357391](https://github.com/iFrankStudio/OCEE/actions/runs/45407357391) @89b31bf **cancelled**，专项结算通过、全量步骤被取消，仍不能视为全量兼容性验收；未声称最新HEAD全量通过。


### 2026-11-24 — 双样本在线系数选择验收、编码特征迁移反例（待验收）
- [在线拟合#45415180427](https://github.com/iFrankStudio/OCEE/actions/runs/45415180427) @fe9d000 **1/1原生**，36轨迹，两根9789B/真实安装620A；全部真实账本、sensor、前两次实测一致、实际寄存器96、正确收据及精确复演通过。DENSE首216A/第二522–523A，选2；SPARSE首216A/第二390–391A，选1；所有grant均读第三offer并有实际系数观测。DENSE1280两组均2项，FIXED费用1480A/7 Gas/余额1A/未完成，FIT费用1433A/0 Gas/余额48A/正常return2；其他17组配对在任务数/Gas/最终A上无差异。DENSE第三真实区间805–806A，SPARSE541–542A。已证明有限候选系数在线适应与一组资源保护收益，不是自主模型创造、持久学习或普适提升；模型开销仍需独立对照。
- [编码特征迁移反例](./experiments/E001/DEV-S29-COST-FIT-TRANSFER-LIMITS.md) @bde1f76，源码/工作流 @4987d7e，[CI #45415609080](https://github.com/iFrankStudio/OCEE/actions/runs/45415609080)。严格复用已验收FIXED/FIT根、相同训练a/b与第三输入长度255，只改变第三字节特征（DENSE_TO_SPARSE与SPARSE_TO_DENSE）；固定九档grant768..1792、seed129、price1/200/200、endowment1400、15tick、36轨迹。冻结存在性预测：前者至少一个FIT正常停2/0 Gas而FIXED正常完成3/0 Gas；后者至少一个FIT系数1/首两实测支持继续且读第三后真实Gas、仅2结算。全部真实账本/实际参数/正确收据/精确复演判据不变，并待结果后与原同训练tape的实际前两区间交叉核对。保留所有反例或红，不调参，不将环境编码开销误作普适模型。无VM/世界/托管改动，G0 GO/G1,G2 NO-GO。
- 全量workspace #45407357391已取消；完整兼容性仍未验收。


### 2026-11-25 — 编码迁移反例验收、实际编码成本特征（待验收）
- [迁移反例#45415609080](https://github.com/iFrankStudio/OCEE/actions/runs/45415609080) @4987d7e **1/1原生**，36轨迹；独立交叉核对原#45415180427日志36/36，exact root/首两实际区间/前三Read时刻/拟合系数相同。negative=[1280]、insufficient=[1024,1152]。DENSE_TO_SPARSE1280，第二成本523A/余额730A/系数2；FIXED完成3、费用1329A、余额352A，FIT正常停2、费用1169A、余额312A，均0 Gas；少一次真实200A报酬、节约160A费用，净损失40A。SPARSE_TO_DENSE1024/1152，第二成本390A、余额607/735A、系数1、第三读后7 Gas、仅2结算、最终29/6A，原同类SPARSE第三可完成。真实账本、正确收据、实际系数、精确复演通过；明确负迁移与成本低估，不是普适学习效益。
- [编码特征协议](./experiments/E001/DEV-S29-ENCODED-COST-FEATURE.md) @043d1ae，源码/工作流 @c4e5fae，[CI #45534972346](https://github.com/iFrankStudio/OCEE/actions/runs/45534972346)。从已验收ADD派生等开销计算RAW/ENCODED，两根均实际读取任务后计算输入字节N与实际序列化payload字节J、均值floor((N+J)/2)，分别选择N或均值作为历史与新任务的成本特征；真实输出仍用N。原加法预测C+新特征-旧特征与guard不变，不增世界/VM权限。固定原两迁移tape、九档grant768..1792、seed129、price1/200/200、endowment1400、15tick、36轨迹。验收实际寄存器93/98与真实付费payload独立重建一致、首区间一致、每臂每tape有后续实际提交、全部账本/收据/复演；实际收益方向仅探索性，保留所有损失。均值、单位系数仍为人工特征设计，不是自主特征发现或持久学习；G0 GO/G1,G2 NO-GO。
- 全量workspace #45407357391仍为已取消，未完成全量兼容性验收。


### 2026-11-25 — 编码特征验收、在线特征选择（待验收）
- [编码特征#45534972346](https://github.com/iFrankStudio/OCEE/actions/runs/45534972346) @c4e5fae **1/1原生**，36轨迹，实际特征寄存器93/98、真实账本、正确收据、精确复演通过；两根7603B/安装484A。RAW特征3/128/255，ENCODED DENSE_TO_SPARSE29/344/406、SPARSE_TO_DENSE29/216/661。grant1152前者RAW两项/224A、ENCODED三项/266A，后者RAW三项/134A、ENCODED两项/92A，均0 Gas；各差一次200A真实报酬及158A费用，净差±42A。其他16组任务数/Gas/余额相同，低预算仍有Gas。真实区间首220A、第二508或376A、第三514或778A，特征不普适占优。
- [在线特征选择协议](./experiments/E001/DEV-S29-ONLINE-FEATURE-SELECTION.md) @e042ed4，源码/工作流 @17818e1，[CI #45535283019](https://github.com/iFrankStudio/OCEE/actions/runs/45535283019)。两根均保存真实N与E=floor((N+J)/2)、前两实际区间成本；第二次实测后若C2>=C1+deltaN+floor((deltaE-deltaN)/2)+32则选E，否则N。初始raw，FIXED_RAW计算但忽略、SELECT第三项使用学习结果。32A为人工保守切换边际，非学习/校准可信度；仅固定递增训练fixture，无一般算术保证。双方匹配实际候选计算开销，原两tape、九档grant、seed129、price1/200/200、endowment1400、15tick、36轨迹。实际双历史、寄存器89选择、独立前两区间重建、两臂同测量、两种选择均出现、真实账本/收据/精确复演须通过；方向性收益仅报告，不调参。未新增VM/世界权限、未实现自主创造特征或持久学习；G0 GO/G1,G2 NO-GO。
- 全量workspace #45407357391已取消，完整兼容性仍未验收。


### 2026-11-25 — 在线特征选择验收、完整学习成本审计、隐藏报酬反例（待验收）
- [在线选择#45535283019](https://github.com/iFrankStudio/OCEE/actions/runs/45535283019) @17818e1 **1/1原生**，36轨迹全部真实账本/传递历史/寄存器89选择/正确产物/精确复演通过。两根10648B/实际安装674A。DENSE首221A、第二526–527A，选择E；SPARSE首221A、第二394–395A，选择N。DENSE_TO_SPARSE1152学习组3项/209A、匹配评价开销固定组2项/169A，均0 Gas，+200A报酬/+160A费用/+40A终余额；其他17组相同任务数/Gas/余额。机制验收不等于部署收益。
- [完整成本审计](./experiments/E001/DEV-S29-FEATURE-LEARNING-COST-AUDIT.md) @3939951，实际原生日志#45534972346/#45535283019共72轨迹独立提取并核对grant+credit-fees=final、1400-credit=payer，提交JSON。每组18环境：简RAW/ENCODED各47任务/5818credit/22321fee/6537final/35Gas；匹配固定学习开销46/5618/22913/5745/42；SELECT47/5818/23073/5785/42。SELECT对简RAW总任务数相同、额外752A运行消耗/7 Gas/每安装190A/3045B，17/18余额更低；DENSE1152多一项但余额少15A，SPARSE1152少一项/少127A/多7 Gas。描述性固定网格，非环境概率或生命周期fitness，安装在不同epoch单列。暂停继续扩展模型复杂度，不选SELECT为默认。
- [隐藏报酬反例协议](./experiments/E001/DEV-S29-HIDDEN-PRICE-DECISION.md) @3939951，源码/工作流 @c5dabcd，[CI #45535701802](https://github.com/iFrankStudio/OCEE/actions/runs/45535701802)。原已验收RAW/ENCODED根不变，明确选取已知决策不同的DENSE_TO_SPARSE1152（机制反例非独立泛化），两组仅第三私有报酬1/400A不同，前1/200、托管1400、seed129、15tick。冻结RAW均正常停2、ENCODED均正常3；同根不同报酬实际动作/ActionResult在第三交付前完全一致，第三交付只归一化a_credited，RAW全轨迹相同；真实账本/正确收据/资源sensor/精确复演不变，低报酬继续生产终余额相对停止为负、高报酬为正。非所有策略不可观察性证明，非通用效用结论。待CI，未新增世界或VM权限。G0 GO/G1,G2 NO-GO。
- 全量workspace #45407357391已取消，仍未验收。

### 2026-11-25 — 隐藏报酬反例原生验收与信息价值边界
- [隐藏报酬#45535701802](https://github.com/iFrankStudio/OCEE/actions/runs/45535701802) @c5dabcd，native job 138941639061 **1/1原生**，四轨迹，exact_projection=true。RAW两臂均2项/credit201/fees1129/final224/payer1199；ENCODED低价3项/credit202/fees1287/final67/payer1198，高价3项/credit601/fees1287/final466/payer799。均0 Gas、正常return、replay=true；根均7603B/安装484A。逐条核对1152+credit-fees=final及1400-credit=payer。第三项实际边际总费用158A，净差-157/+242A。冻结反例通过，仅限已选fixture，不证明一般策略不可区分。
- 离线决策边界：若高价概率p，且假设可无误获知价格并保持原轨迹费用，完全信息相对最佳固定策略的期望增益为min(242p,157(1-p)) A，最大约95.22A（p=157/399）。这是该两点反例的理想上界，不是实际信息获取收益或环境分布估计。后续应先冻结真实收费、绑定任务身份/版本的价格观察契约，并计入VM、观察及决策开销，比较无观察固定策略与付费观察策略；不得免费泄露私有报酬或改变旧默认行为。尚未实现或运行该实验。
- 全量workspace #45407357391已取消，仍未验收。G0 GO/G1,G2 NO-GO；正式E001未校准/预注册。

### 2026-11-25 — S29 付费价格观察契约（待原生）
- [协议](./experiments/E001/DEV-S29-PAID-PRICE-CONTRACT.md)：从已验收隐藏报酬反例推进到收费且身份/版本绑定的当前报价；仅可信世界构造 opt-in，旧快照默认无此能力。8/32/96A 收费阶梯，含过期拒绝、余额不足、真实账本与精确复演。新增定向 CI 与旧反例回归；本阶段仅验证环境契约，不声称 VM 已能价值决策。待原生结果；G0 GO/G1,G2 NO-GO。

### 2026-11-25 — S29 付费报价决策 pilot（待原生）
- [协议](./experiments/E001/DEV-S29-PAID-PRICE-DECISION.md)：上一契约 CI 尚不可读，不宣称通过。新工作流串行执行契约、旧隐藏报酬反例、VM 三策略对照。固定第三项 STOP/CONTINUE 与 QUOTE（实际任务ID、版本绑定、159A人工冻结阈值、保留原流动性门），8/32/96A×低高报价×3根，共18轨迹。报告真实运行及安装开销、Gas、产物、账本、精确复演；不预设盈利或高价成功。固定机制反例非泛化、非学习，待原生。G0 GO/G1,G2 NO-GO。
- 静态复查 @fd0c252 发现根构造错误：ENCODED compute 的源寄存器35传入目标参数98，旧 pilot 断言直接比较两组ID必然失败。修正源参数映射并重新触发同一冻结实验，未更改策略/阈值/样本。连接器仅列PR触发运行，公共 Actions/API访问失败，未取得任何新原生结果；不可宣称已验收。
- [证据读取备援](./experiments/E001/DEV-S29-NATIVE-EVIDENCE-FALLBACK.md)：再次验证公共 Actions/API 不可访问、本地 GitHub DNS 失败且无 cargo，连接器仅 PR 运行。冻结原三项测试及先后门禁，native只读、记录各退出码和白名单原生结果；隔离 evidence job 单独 contents:write，将报告提交至 research-evidence/s29-paid-price-<source SHA>-<attempt> 分支，不写main、不强推。可经普通文件接口读取；须核对源SHA/运行ID/账本，写权限及备援尚未验收。不得把发布成功等同实验成功。

### 2026-11-25 — S29 付费报价原生验收与成本消融
- [原生审计与消融协议](./experiments/E001/DEV-S29-PAID-PRICE-NATIVE-AUDIT.md)，[CI #45589101624](https://github.com/iFrankStudio/OCEE/actions/runs/45589101624) @f201f27，证据分支可读，3/3原生；18策略轨迹独立核对账本和复演。8/32/96A 的QUOTE均值253/229/29 vs最佳固定259.5，差-6.5/-30.5/-230.5；8/32正确低停高产但多花fee+84A，96高价6 Gas未完成；安装702A vs533/534A，独立计量。不选QUOTE为默认。
- 下一消融 BOUND_QUOTE mode3：保留同步内核已绑定的真实查询、code guard、159A阈值与流动性门，去掉重复响应ID/version解析；仅适用于当前可信同步契约。原三根/测试保留，新增24轨迹、真实开销/收据/账本/复演，待CI；不预设正收益。全量workspace仍未验收。G0 GO/G1,G2 NO-GO。
- [分布与安装敏感性审计](./experiments/E001/DEV-S29-PRICE-DISTRIBUTION-SENSITIVITY.md)：从已验收18轨迹离线重加权，p为假设高价频率。现固定控制切换p=3/7；fee8仅在23/57<p<79/171有运行收益，峰值40/7 A，安装差至少168A需30等效独立episode才可能摊销；fee32/96对所有p不占优。历史简RAW/ENCODED跨协议对照峰值33/7 A、额外218A需47 episode；尚非同世界直接比较。不能推断真实p或生命周期fitness，未运行新原生实验。BOUND_QUOTE证据ref尚不存在，保留待验收；本提交不改测试/世界或触发workflow。

### 2026-11-25 — BOUND_QUOTE原生验收、同世界迁移门
- [原生审计与迁移协议](./experiments/E001/DEV-S29-BOUND-QUOTE-TRANSFER.md)，[CI #45612707970](https://github.com/iFrankStudio/OCEE/actions/runs/45612707970) @e4f6463，4/4原生；24轨迹独立核对账本/复演。BOUND在8/32/96A均值270/246/37.5，对最佳固定差+10.5/-13.5/-222；8/32额外VM/反馈开销84->67A，安装702->654A，体积11103->10333B；96高价仍6 Gas无第三项。低费正向仅已选fixture，尚不选默认。
- 冻结迁移实验：原RAW/ENCODED/BOUND根直接置于同一报价世界；3 tape（含新MIXED_MID）×3 grant×2 fee×2隐藏报酬×3根=108轨迹，不改内核/阈值、报告每格差/失败/安装，实际收据账本复演；无最低完成数或盈利预测。待原生。G0 GO/G1,G2 NO-GO；全量workspace仍未验收。

### 2026-11-25 — 报价迁移原生验收、流动性优先消融
- [审计及排序消融协议](./experiments/E001/DEV-S29-LIQUIDITY-FIRST-QUOTE.md)，[CI #45613859968](https://github.com/iFrankStudio/OCEE/actions/runs/45613859968) @efb9a8f，1/1原生，108轨迹独立账本/复演；RAW/ENCODED/BOUND任务96/96/83、余额10572/10436/9196、Gas40/28/46、正常返回30/32/29。BOUND 18格6正12负，正值皆8A；不选默认。DENSE1024/SPARSE1152报价后无第三提交，暴露先询价再判断流动性的浪费。
- 新LIQUIDITY_FIRST仅交换原ENCODED流动性门与报价决策顺序，原阈值159/费用/矩阵不变，拒绝时跳过查询、通过后报价并按原阈值提交；不保证真实足额资源，低价臂多门开销也可能亏损。4根×原36环境=144轨迹，真实账本/产物/复演及成本，待CI。G0 GO/G1,G2 NO-GO；全量workspace仍未验收。

### 2026-11-25 — 流动性优先原生验收、报价表示消融
- [原生审计与表示协议](./experiments/E001/DEV-S29-COMPACT-QUOTE.md)，[CI #45614616021](https://github.com/iFrankStudio/OCEE/actions/runs/45614616021) @717c050，144轨迹独立账本/复演。FIRST相对BOUND查询32->24、Gas46->34、正常29->31、任务83不变、余额9196->9668，18格全部低于最佳简单根；低价通过门臂额外14A，安装659A/10406B，未选默认。
- 新COMPACT同一opt-in收费身份版本契约的2B LE报价表示，旧JSON保持，VM原指令和阈值159不变，FIRST排序不变；七价边界/失效/无余额/旧契约测试及5根×36环境=180轨迹；待原生，不假定盈利。G0 GO/G1,G2 NO-GO；全量workspace仍未验收。

### 2026-11-25 — 紧凑报价原生验收、暂停局部优化、跨epoch资源边界
- [审计及边界协议](./experiments/E001/DEV-S29-EARNED-RESOURCE-EPOCH.md)，[CI #45615030461](https://github.com/iFrankStudio/OCEE/actions/runs/45615030461) @992225a，3/3原生、180轨迹独立账本/复演。COMPACT任务84/余额10520/费用44524/credit12036/Gas28/正常32；相对FIRST余额+852（费用少452、credit多400），18格6正12负，安装661A/10448B vs简根484A/7603B。不选默认，暂停报价局部优化。
- 转向更基础的生命周期经济：现grant_epoch覆盖全部gas_available，赚取余额未独立持久。冻结旧行为四轨迹：25A、price1/100、epoch4零授予、结算后fork早/晚同一普通280B写入；检验真实费、余额过期、payer不退款、正确产物与复演。仅脚本会计边界、无新机制，待原生。若验证再设计独立有限earned账户，不把周期配额等同可累积资本。G0 GO/G1,G2 NO-GO。

### 2026-11-25 — 旧跨epoch边界验收、有限持久收入账本
- [边界CI #45617241323](https://github.com/iFrankStudio/OCEE/actions/runs/45617241323) @1f779d0，1/1原生、四轨迹精确复演：price1早晚Gas/过期6A；price100早Ok20A/过期85A、晚Gas/过期105A；payer149/50不退款、终0A。明确是原配额语义，不把混合余额全称收入。
- [持久收入契约](./experiments/E001/DEV-S29-PERSISTENT-EARNED-ACCOUNT.md)：可信单托管opt-in，earned_a可选字段、总余额接口不变，真实支付双账本、先消耗配额、跨epoch仅保留earned并加入新配额、溢出仅裁新配额，旧默认不变。四配对脚本跨两次零授予、失败原子性/溢出、原边界/报价回归；待原生，未声称自主VM或长期自维持，可信快照非敌对验证。G0 GO/G1,G2 NO-GO。

### 2026-11-25 — 持久收入账本原生验收、自主跨周期消费
- [CI #45618614560](https://github.com/iFrankStudio/OCEE/actions/runs/45618614560) @76b4600，3/3原生，旧边界/报价复现；持久price1留1A、price100跨两次零授予共三次20A工作写入、终45A，旧price100仅一次、终0；payer149/50、溢出裁配额、失败原子性、复演通过。仅脚本机制证据。
- [自主跨周期协议](./experiments/E001/DEV-S29-AUTONOMOUS-PERSISTENT-EARNED.md)：原已验收earn/spend根不变，a/b×price1/1000×持久off/on共8轨迹，付费安装，epoch16授256，step30自主开始、预期31真实结算、32起零授予，原根继续真实2048B工作写入。独立账本含过期/earned/付款方、正确产物/复演、无自主开始后研究者动作；预期唯高价持久成功，待原生。预设任务与时序非自主目标或长期自维持。G0 GO/G1,G2 NO-GO。

### 2026-11-25 — 自主跨epoch消费原生验收、零授予生产链
- [CI #45619699275](https://github.com/iFrankStudio/OCEE/actions/runs/45619699275) @aea36ac，1/1原生，8轨迹独立账本/复演；同根82b103c6…/7367B/469A，a/b均31结算，高价持久组32写2048B、零授予后实际耗295A、终705A、0 Gas/return1；另6臂无工作、12 Gas，低持久保留1A。首次自主VM零授予后以赚取余额消费的证据，非长期自维持。
- [零授予生产链协议](./experiments/E001/DEV-S29-ZERO-GRANT-PRODUCTIVE-CHAIN.md)：可信有限sequence opt-in持久收入，原chain根/任务不变，first1/200/1000×off/on，6轨迹，初256/30启动/32及48零授予，实测后续生产能否获得正净收入、真实产物/账本/复演。200中间档无成功预测；有限预付需求非无限供给，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-25 — 零授予生产链原生验收、盈亏边界
- [CI #45620025376](https://github.com/iFrankStudio/OCEE/actions/runs/45620025376) @de2ef50，1/1原生，6轨迹独立账本/复演。chain根792f320d…/3500B/227A安装；旧三臂仅首项/终0/22 Gas；持久first1终1，first200/1000均31/33/35结算3项、0 Gas/return3、32后收入400/费用406/407、净-6/-7、终194/993且48保留。末端反馈开销不能漏算，尚无正净资本。
- [盈亏边界协议](./experiments/E001/DEV-S29-PRODUCTIVE-BREAK-EVEN.md)：保持原根/任务/授予/时序，持久first200/1000×later150/200/203/204/250共10轨迹，独立固定payer1600（旧1400，明确新对照），含终止反馈的全部post费用，测定真实盈亏及流动性；不把研究者调价当学习或长期市场。待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 生产盈亏边界原生验收、12项有限跨周期链
- [CI #45622044367](https://github.com/iFrankStudio/OCEE/actions/runs/45622044367) @1711c2a，1/1原生、10轨迹独立账本/复演。later150/200/203/204/250，first200净[-200,-6,0,+2,+94]、first1000净[-107,-7,-1,+1,+93]；200/150仅2项/终0/19 Gas，其余3项/0 Gas。首次确认零新增授予后的正净资本，但安装227A/初授256A单列，不是生命周期净收益或自维持。
- [12项有限链协议](./experiments/E001/DEV-S29-LONG-FINITE-PRODUCTION.md)：可信长链独立opt-in、旧三项默认不变、同4096付款上限，根仅loop3->12；first200/1000×later150/204/250、固定payer3750、输入模板a..l、32/48/64零授予，6轨迹及旧链回归、长链约束拒绝。记录真实耗尽/净收入/产物/复演，不强制盈利或完成；待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 12项生产原生验收、同总价顺序风险
- [CI #45651543851](https://github.com/iFrankStudio/OCEE/actions/runs/45651543851) @2cd8921，2/2原生、旧6轨迹复现、新6独立账本/复演。根0e1bde31…/3501B/227A；first200/1000×later150/204/250净[-200,+173,+679]/[-422,+172,+678]，终[0,373,879]/[578,1172,1678]。200/150仅2项35 Gas，其余12项31..53结算/0 Gas/return12；48后仍有生产，64仅保留余额；1000/250付款池3750耗尽，非持续市场。204长期post均费188.27/188.36A，终止开销摊销，不是普遍阈值。
- [顺序风险协议](./experiments/E001/DEV-S29-PRICE-ORDER-LIQUIDITY.md)：原12根/世界不变，first200/1000×FLAT/LOW_FIRST/HIGH_FIRST/INTERLEAVED共8轨迹，后11项总价统一2244A，混合价多重集相同、仅顺序不同。测实际结算/净收入/留存payer/min post-tick余额/复演，非内生策略、不预设盈利或完成；待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 顺序风险原生验收、前缀资本门槛
- [CI #45652163545](https://github.com/iFrankStudio/OCEE/actions/runs/45652163545) @2af255f，1/1原生、8轨迹独立账本/复演。first200 FLAT/HIGH_FIRST均12项/终373；LOW_FIRST/INTERLEAVED均2项/终0/35 Gas/付款余3400；first1000四组均12项/终1172、min post-tick分别960/819/960/924。后11项可得总价2244一致，确认早期流动性阻断后续盈利，而非总机会不足。
- [前缀资本边界协议](./experiments/E001/DEV-S29-PREFIX-CAPITAL-BOUNDARY.md)：从已验收高资本逐结算账本推导费用先于支付的累计最大缺口187/328/187/223；假设三位数首收入反馈少1A，冻结186/327/186/222预测，各±1与本值共12轨迹，原根/世界/价格序列保持。预测失败也保留，非个体先知或自主储备策略，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 前缀资本边界原生验收、个体内历史估计
- [CI #45740483420](https://github.com/iFrankStudio/OCEE/actions/runs/45740483420) @38d1807，1/1原生、12轨迹独立账本/复演。预测186/327/186/222各±1完全命中：低1A分别1/5/1/2项、1 Gas/部分正常返回/终5A；门槛及高1A均12项/return12/0 Gas/post费2071/净+173。仅当前路径的局部门槛，不是未来先知或全局单调。
- [历史估计协议](./experiments/E001/DEV-S29-RESERVE-HISTORY.md)：不改世界，原12任务四tape×first1000/1500；新根从真实READ/WRITE费用及credit在VM内计算累计最大支付前缺口，首项bootstrap排除，12项后真实付费写6B历史记录（缺口/累计费/credit），独立逐tick oracle复核及复演；末次结算后的保存与反馈成本单列，不假定盈利，不含研究者预计算门槛，不宣称已学会未来决策。待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 自主历史估计原生验收、学习经济负证据
- [CI #45741838365](https://github.com/iFrankStudio/OCEE/actions/runs/45741838365) @69cf3de，1/1原生、8轨迹独立账本/复演，均12项/54付费保存/0 Gas；FLAT/LOW_FIRST/HIGH_FIRST/INTERLEAVED历史缺口942/996/888/942、末次结算费2982/credit2244、后续92，总post3074/净-830，终170/670；根7895B/502A，对同first1000简根post2072/净+172、额外1002A及安装275A。学习记录只适用于带仪器根，不是简根门槛；不选默认。
- [费用表示消融](./experiments/E001/DEV-S29-RESERVE-FEE-REPRESENTATION.md)：opt-in自主JSON附f=真实两费之和，权威账本不变、旧默认不变，新历史根仅合并两处提取，简根/历史根×原/附f四匹配臂×四tape=16，含反馈新增字节/真实安装/保存开销，独立oracle复核；待原生。若仍亏暂停表示微调，转向选择性测量或复用价值。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 费用表示消融原生验收、选择性测量
- [CI #45742688425](https://github.com/iFrankStudio/OCEE/actions/runs/45742688425) @b2b8900，1/1原生、16轨迹独立账本/复演，均12项/0 Gas；简根原/附f post2072/2102、净172/142；历史原3074/净-830，合并f四tape post2693/2690/2687/2689、净-449/-446/-443/-445，安装482A/7577B；记录精确，仍较简根多615..621A运行/255A安装。不选默认，停止表示微调。
- [选择性测量协议](./experiments/E001/DEV-S29-SELECTIVE-COST-SAMPLE.md)：世界/反馈不变，简根与仅测slot1或11的两根×四tape=12匹配轨迹，真实两tick费用与credit、12项后付费保存6B，独立oracle/复演/全部成本。单点非完整储备、非无偏反事实，slot由研究者选择；不预设盈利或自主选择，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 单次采样原生验收、经验参与实际决策
- [CI #45744462831](https://github.com/iFrankStudio/OCEE/actions/runs/45744462831) @9022faa，1/1原生、12轨迹独立账本/复演、均12项/0 Gas；8采样臂精确6B/54保存，样本费239A、credit随环境；简根/slot1/slot11 post2072/2234/2235、净172/10/9，终1172/1010/1009；采样额外运行162/163、安装198A，较完整学习额外运行1002降约84%，不证明生命周期或信息价值。
- [经验决策协议](./experiments/E001/DEV-S29-SAMPLE-LIQUIDITY-GATE.md)：世界/反馈不变，简根/采样/采样+资源查询忽略比较/同计算使用经验门四臂×first250/350/1000×四tape=48；第二次真实结算后读取余额、与自身样本成本比较，低则返回2，不反复查询；观测/计算/安装全收费、复演，停止不等于成功。只同episode内复用，未验证持久复用、固定阈值优势或自主形成策略，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 经验门原生验收、固定阈值转移对照
- [CI #45750886679](https://github.com/iFrankStudio/OCEE/actions/runs/45750886679) @3783a78，1/1原生、48轨迹独立账本/复演。sham/gate各84项，6停止臂同2项却分别留95/41/149/41/141/141 vs0/3/0/3/2/2，余额合计5016/4418（+598），Gas0 vs204，安装均522；简根仍多项优势，样本238/239近常数，未证明学习相较固定阈值的价值，不选默认。
- [固定/学习阈值迁移协议](./experiments/E001/DEV-S29-SAMPLE-THRESHOLD-TRANSFER.md)：简根/sham/同成本固定239/自样本四臂，first350/450/550/1000×sample与target短长组合，共64轨迹；价204不变，长输入96×255，旧任务算法与世界不变。测量/查询/算术同成本，隔离比较数值与使用；独立账本/复演，不预设盈利或完成，检验过度保守及低估，不宣称持久复用，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 阈值迁移负证据、有限拒绝机会契约
- [CI #45753357332](https://github.com/iFrankStudio/OCEE/actions/runs/45753357332) @79a8337，1/1原生、64轨迹独立账本/复演。简/sham/固定/学习总项140/106/106/86，终余额7700/4429/4429/4412，Gas179/290/290/290；固定同sham，学习在1000长样本两臂停止，长长+90/少10项、长短-107/少10项，总-17/少20项，低资本长样本常在门前失败。停止当前采样阈值路线，不选默认。
- [有限拒绝契约](./experiments/E001/DEV-S29-DECLINE-OFFER-CONTRACT.md)：可信2..3序列独立opt-in，普通付费create-only写decline marker（精确8B版本）推进非末项，无收入/退款/补资，版本=结算+拒绝，payer仅真实结算。旧默认不变、非法marker不推进、最后不拒绝、旧/重复不付款。脚本契约与旧报价/零授予回归，待原生；仅选择基础设施，未宣称自主选择或学习。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 拒绝契约原生验收、自主有限机会选择
- [CI #45785495729](https://github.com/iFrankStudio/OCEE/actions/runs/45785495729) @d4ab36f，3/3原生；拒绝契约费82/收入200/终618/payer1，结算0与2/拒绝1/复演，旧报价及6零授予轨迹复现；仅脚本契约。
- [自主选择协议](./experiments/E001/DEV-S29-AUTONOMOUS-DECLINE-CHOICE.md)：同可信3项拒绝世界、简根/同计算接受/固定拒绝/按可见长度≥32拒绝四臂，first350/650/1000×中项短/96长×中价1/600=48，末价400/payer2200，32起零授予；真实拒绝、后续生产、完整费/账本/复演。价格隐藏、规则研究者设计、拒绝不等于成功，不预设盈利，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-26 — 自主拒绝原生验收、付费机会摘要契约
- [CI #45840392580](https://github.com/iFrankStudio/OCEE/actions/runs/45840392580) @fc3d91e，1/1原生、48轨迹独立账本/复演。简/同计算接受/固定拒绝/选择性结算31/31/22/27，拒绝0/0/12/6，终余额9124/9018/7088/8128，Gas61/61/40/59；650长低价选择514>简448，长高价514<简1047；350长拒绝后仍耗尽。成本不等于价值，完整输入解析侵蚀拒绝收益，不选默认。
- [付费机会摘要契约](./experiments/E001/DEV-S29-OFFER-SUMMARY-CONTRACT.md)：可信2..3拒绝世界独立opt-in，精确6B当前标识/版本/长度/真实报酬，不含输入/答案/未来，不预约或拨款；旧默认不变，fee1..128，错/过期/末态收费拒绝，余额不足不收费。脚本2/8/32、结算/拒绝/版本/余额与旧契约回归，待原生；尚非选择策略。G0 GO/G1,G2 NO-GO。

### 2026-11-28 — 机会摘要原生验收、摘要先行生产选择
- [CI #45841441911](https://github.com/iFrankStudio/OCEE/actions/runs/45841441911) @6a89405，3/3原生，summary fee2/8/32总费59/107/299、收入700、终1141/1093/901、payer1，结算2/拒绝1、旧报价与拒绝契约复现，独立账本/复演；仅契约证据。
- [摘要选择协议](./experiments/E001/DEV-S29-SUMMARY-CHOICE.md)：同3项世界，简根/摘要同成本接受/固定拒绝/报酬≥200+2×长度接受四臂，first350/650/1000×短长×价1/250/600×fee2/32=144轨迹；末价400/payer2200，32起零授予。摘要先行、拒绝不读取完整中项、所有成本实付、真实结算/拒绝/复演。阈值由研究者冻结非学习，不预设盈利、待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-28 — 摘要价值选择原生验收、条件流动性门
- [CI #46147954240](https://github.com/iFrankStudio/OCEE/actions/runs/46147954240) @5008d8e，1/1原生、144轨迹独立账本/复演；fee2/32各18格，简/摘要接受/拒绝/价值终余额13606/12617/13254/15022及13606/11873/12714/14521，价值相对简+1416/+915、结算43 vs47、Gas20 vs82，额外安装235A未收回，非生命周期优越。350长高价仍失败，信息价值与支付能力不同。
- [条件流动性门协议](./experiments/E001/DEV-S29-SUMMARY-LIQUIDITY-CHOICE.md)：简/旧价值/长可接受任务查询余额但忽略/同成本500A门四臂，first350/450/550/650/1000×短长×价250/600×fee2/32=160，零授予、旧价值门不变，余额查询真实付费，拒绝与后续生产独立审计，未假定盈利；500A研究者冻结非学习，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-28 — 条件流动性门原生验收与停止固定阈值调参
- [CI #46153804070](https://github.com/iFrankStudio/OCEE/actions/runs/46153804070) @a7bb0fc，native/evidence 成功，1/1 原生（23.82s），[原始报告](https://github.com/iFrankStudio/OCEE/blob/research-evidence/s29-paid-price-a7bb0fc171b278ebd09e4dcaa409523d95b9923a-1/experiments/E001/evidence/s29-paid-price-report.txt) 160 个唯一格，独立账本/确定性复演通过。简/旧价值/sham/500A门各40格，终余额34556/31508/31081/31330，结算112/102/102/102，拒绝0/10/10/16，Gas84/61/76/36，安装227/462/569/569 A每格。
- 同成本配对仅6格改变：长高价 first350 fee2/32 终余额差-67/-27，450 +443/+412（各多1结算），550 -256/-256（各少1结算）；其余34格无终余额、结算或Gas差。门相对sham总+249 A、Gas少40、结算净零；相对旧价值总-178 A且每格多107 A安装。拒绝不等于维持，Gas事件不等于独立死亡数。停止当前固定阈值调参，不选默认。
- 下一证据缺口：有限三项夹具不能检验一次安装后的跨机会复用、持续收入及真实策略修订成本；先明确有限连续机会契约与无补资对照，再考虑策略修改，避免重复已失败的采样阈值迁移。此为工程/开发实验负证据，非自主学习或开放演化；G0 GO/G1,G2 NO-GO，正式E001未校准/预注册。仅补录既有原生证据，不声称新原生运行。

### 2026-11-29 — 有限连续机会复用协议
- 从已审计main 2f96348继续，结束固定阈值调参。新增可信12项summary+decline组合契约，沿用4096付款池、普通真实计费、非末项拒绝、旧3项兼容。无补资/重装/重启。
- [连续复用协议](./experiments/E001/DEV-S29-REPEATED-SUMMARY-CHOICE.md)：简/摘要接受/摘要拒绝/冻结价值门，first350/650/1000×4同多重集顺序×fee2/32=96；四决策槽1/4/7/10，普通短项250，选择项短1/长250/短250/长600，后续总价2851，付款池4096，32起零授予，单次安装、逐tick账本/复演、每三项里程碑及安装差额，非长期开放市场或学习；旧契约回归与新原生待验收。G0 GO/G1,G2 NO-GO。

### 2026-11-29 — 连续复用原生验收、实际试验驱动的策略状态选择
- [CI #46220725864](https://github.com/iFrankStudio/OCEE/actions/runs/46220725864) @11baf3e，3/3原生、96唯一轨迹独立账本/复演；fee2/32各12格，简/摘要接受/拒绝/价值终10436/6293/7108/9519及10436/4905/5060/7945，价值比简-917/-2491，额外安装279；350 fee2固定拒绝四tape均8结算4拒绝/净-74，简仅INTERLEAVED完成。非普遍优势、不选默认、停止固定门调参。
- [实际试验策略选择](./experiments/E001/DEV-S29-TRIAL-POLICY-REVISION.md)：简/旧价值/试验选较高实际余额增量/同试验固定接受/同试验固定价值，first650/1000×四tape×fee2/32=80；1/4/7真实付费资源查询，先accept后value，比较两段真实增量，7付费写1B策略并在7/10使用；同计算对照，完整账本/复演/安装，顺序及任务差异混杂，不预设盈利、非自改代码或持久重启复用，待原生。G0 GO/G1,G2 NO-GO。

### 2026-11-29 — 策略试验负证据与赚取资源支付代码替换
- [CI #46221071081](https://github.com/iFrankStudio/OCEE/actions/runs/46221071081) @ff25bd5，1/1原生、80唯一轨迹独立账本/复演。fee2/32各8格，简/价值/试验选/试验固定接受/固定价值终9684/8876/5551/7200/5751及9684/7916/5343/6179/5250，试验选择相对同成本固定接受-1649/-836，安装902 vs227/506；16选择均保存但收益混杂且成本高，不选默认、停止顺序试验调参。
- [赚取资源支付代码替换](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md)：同12项世界，简/价值/价值运行至6付费安装简根但保留/同安装并CAS激活四臂，first650/1000×四tape×fee2/32=64；候选为研究者给定6项简根字面量，初始未安装，32起零授予，真实赚取资本付费、实际active hash及版本、重置后继续生产、完整账本复演。不预设成功/盈利、非自主生成或升级时机选择，待原生。G0 GO/G1,G2 NO-GO。


### 2026-11-30 — 自筹代码替换原生验收及付费自身代码重构
- [CI #46244434443](https://github.com/iFrankStudio/OCEE/actions/runs/46244434443) @e5f5a76 原生1/1、64轨迹账本/复演；fee2/32各8格，简/价值/安装/激活终9684/8876/3978/4072及9684/7916/2601/3712，16安装对照及16激活全安装、16激活全切换；激活各6/8完成，安装6/8及5/8，激活比价值基线-4804/-4204。真实零授予赚取资本支付可执行替换成立，经济优势不成立。
- [原协议及下一闸门](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @745665b；实现 @a592842、工作流 @758aa2e。原四臂另加从当前自有活动根付费Read、按固定字节切片和小段补丁拼接同一6槽canonical候选、安装/安装激活两臂，96轨迹。先读active取得自身实际hash，再读真实版本；候选hash及切片位置/补丁由研究者预设，宿主不生成候选，验证同字节/普通CAS/独立账本复演，保留VM反馈解码、gas和成本失败，零新增原语。记录初装字节及费用、slot6至安装前累计费用（含该slot内安装tick与失败尝试）、成功读取次数、切换/后续生产。待原生，非自主发明。G0 GO/G1,G2 NO-GO。


### 2026-11-30 — 全读重构负证据及有偿精确区间重构
- [CI #46407423748](https://github.com/iFrankStudio/OCEE/actions/runs/46407423748) @758aa2e，1/1原生96轨迹；旧4臂复现。紧凑全读安装/激活fee2/32终5200/4720及5176/4696，32/32真读active及自身版本、0安装/0激活/0完成，1056次Gas；根B16483/16651降至11776/11944，初装A1039/1049降744/755，但JSON数组反馈单指令计费超2000A slice和可用资本构成屏障，不能把验收通过当重构成功。
- [后续协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @39e7c2c；新增开发世界普通付费Read精确自有区间/ACL/边界/低资源契约 @af34a125，既有VM两段读取和重构同候选 @ba81c684，[工作流 @da6793c](https://github.com/iFrankStudio/OCEE/commit/da6793cd5207b0bb7163834c75a53923a7c17441)。原六臂+区间安装/激活，128轨迹、保留旧预算/同候选/同产物，记录实际反馈字节及range费、账本复演。待原生；不增加授予，不预设盈利，不宣称自主发明，研究者固定补丁和时机。G0 GO/G1,G2 NO-GO。


### 2026-11-30 — Exact-range reconstruction native negative result
[CI #46415755239](https://github.com/iFrankStudio/OCEE/actions/runs/46415755239) @da6793cd5207b0bb7163834c75a53923a7c17441: native and evidence jobs completed successfully; raw native log confirms paid_own_range_contract and s29_range_earned_code_replacement_native each 1 passed / 0 failed (latter 135.85s). [Raw report](https://github.com/iFrankStudio/OCEE/blob/research-evidence/s29-paid-price-da6793cd5207b0bb7163834c75a53923a7c17441-1/experiments/E001/evidence/s29-paid-price-report.txt): 128 trajectories, all replay=true. Full-read modes 4/5 (32 traces) versus range modes 6/7 (32 traces): maximum feedback 40730 vs 8399 B, construction fees 9168 vs 23000 A, final balances 19792 vs 5960 A, Gas events 1056 vs 1032, candidate installs and switches zero in both. Range arms executed 56 successful range reads in total. Smaller feedback did not reduce total cost; do not promote range reconstruction or increase grants. Construction fees include failed attempts and are not a pure decoder benchmark. Next proposed discriminating test: isolate generic binary payload feedback versus JSON on identical authorized reads, measure actual decode and total paid cost with unchanged slice/earned budgets and exact bytes, include denied/insufficient-resource controls and replay. Only proceed to reconstruction if this isolated comparison supports it; no privileged synthesis or free reads. Proposed only, not implemented. G0 GO/G1,G2 NO-GO; formal E001 unregistered. No new native or workspace run claimed for this documentation audit.


### 2026-12-01 — 二进制反馈独立成本辨识
- 前轮区间128轨迹仍0构造，停止继续调区间。新增显式自主VM `ReadBinary` 复用完全相同普通 `Action::Read`、ACL/费用/审计/世界状态，反馈为稳定状态码1B+成功真实payload；错误仅状态码、无费用字段，旧JSON/费用反馈保持，不开放隔离Exec新能力。代码 @bd333f0/@c80e28c/@6621c45。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @1f90363，原生probe @40bdb55，CI触发 @5ad74a3。6配对12轨迹（256/1024/3281B×赚取650、3281×1000、3281×32低资源、256外属），真实31首收据、32零授予，同普通Read实际结果/ACL/费用、相同SHA256验证、独立账本和复演，记录反馈长度/解码+摘要+返回实际费用，保留失败。新增开发ABI并非正式E001原语不变性；不生成或激活候选，先验收再判断是否回到重构。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 二进制反馈原生验收及重构配对复验
- [CI #46581292158](https://github.com/iFrankStudio/OCEE/actions/runs/46581292158) @5ad74a3，1/1原生12轨迹，独立账本及复演。650A条件下256/1024B JSON与binary总成本193/81、596/189A；3281B×650/1000 JSON均未完成（实际支出74/818A为截尾，不作成功成本比较），binary均509A完成，反馈11778/3282B。32A及外属拒绝均正常，binary失败明确返回0。支持重构复验，不代表盈利或自主创造。
- [协议与证据](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @d372712；源码 @ed8864f、CI触发 @9d4468d。复验旧JSON区间6/7和新增binary区间8/9，16环境格共64轨迹，仅两次区间读取改变反馈表示，保留原候选/时机/读写权限费用/资源/普通CAS/安装及激活对照。状态与精确长度检查、真实反馈及实际候选字节、账本复演；失败保留。待原生，研究者固定补丁和hash，非自主发明；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 自筹自身代码重构原生成立，经济失败与单次拼接复验
- [CI #46581845990](https://github.com/iFrankStudio/OCEE/actions/runs/46581845990) @9d4468d，1/1原生64轨迹，JSON区间32轨迹0安装/激活，binary区间32轨迹8安装、激活臂4/16切换、2/16切换后继续实际收入（共3收据），0完成，Gas 1032/622，最大反馈8399/2475B。成功4切换构造1087A+激活29A、终1/1/18/1A。首次真实赚取资本→自有代码读取→同canonical候选构造→实际安装激活→部分继续生产闭环；不证明盈利、自主发现或持续演化。
- [协议与证据](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @816b8c7，通用有界Concat4及VM等价/计费probe @450252f，配对8/9与10/11 @3a0a317，CI触发 @375e461。仅三次拼接变一次输出复制，保持字节长度计费、类型/最大值校验、真实源/候选/资源/时机/读写CAS，64轨迹，保留失败。若仍无生产储备，停止连续表示优化转投资可行性/储备研究。待原生；新增开发VM opcode，非正式E001不变性。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 单次拼接原生验证及投资流动性闸门
- [CI #46582380901](https://github.com/iFrankStudio/OCEE/actions/runs/46582380901) @375e461，Concat4契约与64轨迹原生均通过；原binary→fused安装8/32→24/32、切换4/16→8/16、切换后付费生产2/16→4/16、全链完成0/16→3/16，成功切换构造1087→865A，激活29A，Gas622→749；3完成终335/275/335A。最终余额远不及无投资旧价值根，无盈利证据。停止连续表示优化。
- [冻结协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @d48a841，代码 @b640618，CI触发 @6bdb186。64匹配轨迹（1无投资/11无闸门/12同付费观察无条件投资/13执行闸门），slot6真付费资源状态，1158A=已测865构造+29激活+200首短任务储备+64暂定观察决策余量，低于则保留旧根继续生产。并非全tape保障或收益预测，不做阈值搜索；记录实际门控成本/路径/切换余额/产物/独立复演，必须对比不投资。无新原语/资源，研究者预设预算和时机，非自主学习；待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 投资储备原生负收益及候选价值辨识
- [CI #46592207988](https://github.com/iFrankStudio/OCEE/actions/runs/46592207988) @6bdb186，64轨迹账本复演通过。无投资/强制/付费观察sham/储备门控终16792/1514/1228/11072A，完成16/3/1/13，Gas0/373/297/45，门控12拒4接受且4激活后生产。保留流动性相对强制投资有效，相对无投资仍亏5720A；不调阈值。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @593eeaf，源码 @51d9011，CI触发 @055310d。48轨迹（1无投资锚点、14双方初始真实付费预装候选但保持旧根、15同预装后slot6真实CAS），仅候选构造成本从生产窗移至双方setup。记录slot6余额及tail实际费/收入/最小余额/完成、独立账本复演；比较配对尾段净增益15−14（含CAS）能否偿付既有865A构造安装成本。不是自主重构证据或普遍上界，无新原语/未来信息/外部补给。待原生；若不偿付则拒绝此候选/时域，转候选价值创造。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 旧候选价值不足及生产效率候选辨识
- [CI #46592665737](https://github.com/iFrankStudio/OCEE/actions/runs/46592665737) @055310d，48轨迹全完成、账本复演通过；14/15同prefix余额，尾段配对增益LOW_FIRST/REVERSE fee2/32 +167/+227A，HIGH_FIRST/INTERLEAVED -73/-13A，均两首价重复。16格合计+1232A但无一覆盖既有865A构造成本；双方实际预装费用，根体积导致setup753/788A差35。拒绝旧候选/时域，不再调储备门槛。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @d7a1b99，源码 @c74e256，CI触发 @83a365a。新候选保留绝对slot及旧价值策略，余6轮，既有ReadBinary读取offer/summary，普通Slice去状态码，保留inner JSON、产物验证、Write及收益核验。16/17双方真付费预装、保留/slot6激活，同16格32轨迹，比较增量尾段收益/最低资本/setup、同任务同产物账本复演。无新原语/补给；新候选构造成本未知，旧865仅参考，预装为价值筛选非自主创造。待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 生产效率候选正收益及较早回收期辨识
- [CI #46593442790](https://github.com/iFrankStudio/OCEE/actions/runs/46593442790) @83a365a，32轨迹全完成、复演；16/17同prefix、同任务选择及收入，尾段费10276/10756→8184/8664A，16格净增4184A，每格+167或+356A。真实效率正向，不证明自筹改造盈利；setup1027/1062A为合并费用，必须单列候选写入成本。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @7e9e018，源码 @8acbc23，CI触发 @4a33de1。固定slot3提前切换，余9任务，18/19同真实付费预装候选保留/激活，同16格32轨迹；任务、价格、资源、时域不变，记录实际候选写入费/字节、尾段增益、CAS、最小余额、账本复演。写入成本是自筹构造必要下界；若不能回收则不进入整根构造，转小粒度可复用改造或另证持久服务时域。预装为反事实干预，非自主创造；待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 整根投资回收下界失败，局部持久策略复验
- [CI #46596436806](https://github.com/iFrankStudio/OCEE/actions/runs/46596436806) @4a33de1，32轨迹全完成、0 Gas、账本复演；slot3提前切换18/19增益LOW_FIRST/REVERSE +450、HIGH_FIRST +297、INTERLEAVED +414A，16格合计6444A。候选7876B、实际单独写入495A，无一格覆盖写入必要下界，未计构造，停止该时域整根投资路线，保留已验证重构能力。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @07e1a51，源码 @6583243，CI触发 @6a97962。1旧根锚点/20付费sham/21付费效率策略，同16格48轨迹。根初始付费包含两条生产路径，slot3真实普通create-only Write一字节自有策略、付费ReadBinary后按真实反馈选路径；无预装独立候选、无根切换/新原语/补给，记录实际策略费及额外setup/storage、同产物/收益、账本复演。必须优于sham与原基线，另计初始成本。只是研究者固定策略选择，非自主代码发明或学习；若通过再做经验选择与策略记录因果干预。待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 局部策略原生运行正收益但全生命周期负收益，共享图复验
- [CI #46597751035](https://github.com/iFrankStudio/OCEE/actions/runs/46597751035) @6a97962，48轨迹全完成、0 Gas、复演；1/20/21终16792/15720/22436A，同产物及任务选择，21对sham+6716、对原根+5644A；策略两步实际费66A/格。根7959→17367B、初装506→1094A，完整差额5644−16×588=−3764A，运行正向但复制双路径的初装未回收。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @9abd302，源码 @a20b49f，CI触发 @b1af3ae。22/23共享同一任务处理/筛选/产物/收据/循环图，仅读取wire adapter分流，通过现有续体Bool传递真实策略读取结果；同付费策略/原锚点1、16格48轨迹，额外分支开销及初装实计，比较final−setup、尾段净值、产物、账本复演。无新原语/资源，仍研究者固定策略，待原生；只有全生命周期支持或独立论证摊销时域后才进经验选择。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 共享图原生接近回本，补固定高效支配对照
- [CI #46608113546](https://github.com/iFrankStudio/OCEE/actions/runs/46608113546) @b1af3ae，48轨迹全完成/0 Gas/复演；1/22/23终16792/15240/21556A，23对sham+6316、对旧根+4764A，根13271B/初装838A；全生命周期差额4764−16×332=−548A（8格+13、4格−140、4格−23）。不再调表示，未达汇总盈利闸门。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @0051b9d，源码 @16f79af，CI触发 @aeddc51。1/24固定JSON与从entry固定binary，32匹配轨迹同任务/选择/产物/费用/资源、真实初装和账本复演，无策略写入或改造；比较旧基线及历史同格23，防止把劣质固定对照的优势当自主学习价值。若固定高效支配，归档wire格式选择为工程优化，转真实相对行动价值变化（如付费信息获取的效用异质性，固定策略/留出对照），不人为强造适应需求。无新原语，待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 固定高效策略支配，转真实信息价值交叉
- [CI #46609036983](https://github.com/iFrankStudio/OCEE/actions/runs/46609036983) @aeddc51，32轨迹全完成/0 Gas/账本复演；1/24终16792/24720A，初装506/501A，固定binary每格+495或496A；历史同格23终21556、初装838A，固定binary全部16格运行及全生命周期支配，后者全周期差8556A。归档wire格式为工程优化，非适应性证据，保留已验重构能力。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @d25d413，源码 @8f858f7，CI触发 @a1eba8e。25固定盲生产/26固定付费summary选择，共享binary生产/真实费用/零授予/原12任务窗。四冻结tape：低收益富集（四1A、两长两短）、高收益富集（四短250A）、混合先亏/先盈（同两长1A与两短250A反序），首价650/1000、summary费2/32，共32轨迹，配对同价格、同4096托管上限，无环境标签输入。保留失败，比较全周期净值/完成/账本复演；须先验固定策略实际收益排序反转，才进经验选择。无新原语或补给，固定策略因果筛选非学习。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 信息价值真实交叉，付费经验迁移对照
- [CI #46609672972](https://github.com/iFrankStudio/OCEE/actions/runs/46609672972) @a1eba8e，32轨迹全完成/0 Gas/账本复演。26−25运行增益LOSS_RICH fee2/32 +319/+199A，GAIN_RICH −281/−401A，混合+99/−21A；初装501/225，计入差额后分别+43/−77、−557/−677、−177/−297。16格终20416/20400A，局部优劣真实反转而总量近似持平。非学习证据。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @dc467c3，源码 @9b660e5，CI触发 @7fa3c87。25/26固定盲/筛选、27/28同两次付费前缀观察后固定盲/筛选、29两次实际decline成功才继续筛选；计数来自真实收据与VM续体，无tape标签/未来信息，后段规则冻结。原四tape+两交替留出顺序、两首价/两fee，5臂×24格=120轨迹。实际费用、相同任务/托管上限/零授予、全周期净值/尾段/完成/账本复演，保留反转失败，不调阈值；研究者预设决策规则，尚非学习算法创造或自主代码进化。待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 前缀经验迁移负结果及可逆收据策略
- [CI #46646778241](https://github.com/iFrankStudio/OCEE/actions/runs/46646778241) @7fa3c87，120轨迹全完成/0 Gas/账本复演；25/26/27/28/29终30304/30600/28928/29736/28984A，29对同采样固定27+56、28−752A，对固定26−1616A；计入初装相对固定盲−10080A。稳定环境匹配较佳采样臂，反转及交替全部选错较佳臂；不调原阈值。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @07a658b，源码 @1cea795，CI触发 @a61e496。30/31/32同首个付费采样，后续最新不确定slot实际decline成功或生产收据<200A置true、否则false，30据状态可逆决策、31/32固定盲/筛选，状态处理同图；另25/26固定对照，同六tape/两首价/两fee共120轨迹，真实费用、同任务/零授予/复演、全周期差额。200A为预设低收入代理非净利润，原tape非独立留出，不增加世界/VM原语或未来信息。待原生；非自主规则创造，G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 滚动经验负收益及有限策略收益包络
- [CI #46652739442](https://github.com/iFrankStudio/OCEE/actions/runs/46652739442) @a61e496，120轨迹全完成/0 Gas/账本复演；25/26/30/31/32终30304/30600/28092/27008/28704A，30对同图31+1084、32−612A，对前缀29−892A，计初装相对固定盲−11764A；交替环境显著反向预测。停止经验规则调参。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @7f25008，源码 @f41d257，CI触发 @1f033f8。33..48穷举四不确定slot的16固定观察mask，另25紧凑盲基线；六tape×两fee×首价650（既往1000不改排名），204轨迹，同实际任务/费用/托管上限/零授予/账本复演。审计者事后选各格最优及跨格最优固定mask，比较运行/初装调整收益包络、原学习臂匹配子集；无未来信息输入、非可部署oracle或普遍上界。若事后收益亦不足，停止短任务族学习经济优化，独立论证持久工作环境。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 短时域收益包络全周期失败，有限持续服务复验
- [CI #46667659408](https://github.com/iFrankStudio/OCEE/actions/runs/46667659408) @1f033f8，204轨迹全完成/0 Gas/复演。25紧凑盲/同图mask0/跨格最佳mask15/事后逐格包络终13052/12032/12840/14556A，初装2700/6804/6804/6804A；包络相对紧凑盲运行+1504但全周期−2600A，12格全负（−53..−427），不再短时域调学习规则。仅有限固定时序/图包络，非普遍上界。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @42364d6，源码 @be0af38/@5a15b11，CI触发 @67850eb。独立受信24任务持续服务构造器、有限预承诺8192A托管，保留旧3/12任务4096上限，拒重复/超限/不足；无补给/新VM操作，仍首价650、bootstrap256、32后零授予、同单项价格/fee、原六tape各重复两次。49/50固定盲/筛选共24轨迹，真实费用、所有epoch账本及复演，全周期回收比较；额外payer承诺显式，不是免费个体资源。重复需求仅摊销试验非真实开放经济/泛化，若仍无充分交叉不单为正结果延长时域。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 持续服务原生全周期交叉，周期经验复用对照
- [CI #46673605639](https://github.com/iFrankStudio/OCEE/actions/runs/46673605639) @67850eb，24轨迹全完成/0 Gas/复演；49/50终19924/19344A，初装225/524A，计初装总差−4168A。低收益富集fee2/32净增+266/+26A，高收益−934/−1174A、混合/交替−174/−414A。真实局部回本，非整体适应盈利；保持24任务及承诺，不再扩时域。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @129513d，源码 @1c62fd3，CI触发 @40d564f。49/50固定盲/筛选，51/52/53同第一轮4次付费观察、实际decline成功以ReplaceByte记录四字节VM续体记忆，第二轮同索引ByteAt后固定盲/固定筛选/据记忆选择；仅分支目标差。六旧重复tape及两第二轮移相干预（同前缀同总机会），两fee，80轨迹、首650、同8192托管/零授予/24任务窗。审计slot12边界尾段、初装全周期、真实收据/账本复演，保留错误迁移；周期索引研究者预设、无新原语或环境标签/未来信息，非自主发现周期或规则创造。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 周期经验验收证据缺失，补记忆因果审计并重触发
- @40d564f 对应原生证据分支404，commit workflow查询空（已知前轮成功提交也返回空），不可判断是否运行或失败，不宣称结果。
- @9dbed0f 在slot12首次真实offer读取时核验VM等待续体forwarded首个值恰等于实际前12项decline记录重构的四字节记忆、第二值为slot12；完成采样臂必须观察到此边界，报告phase_memory。只读审计，不改变行为或输入。@6360f93 重触发同80轨迹，失败附有限上下文；[协议补记](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @545f69f。无新实验机制、资源或规则，待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 周期经验原生复验与直接记忆干预
- [CI #46681076681](https://github.com/iFrankStudio/OCEE/actions/runs/46681076681) @40d564f 与 [CI #46681675811](https://github.com/iFrankStudio/OCEE/actions/runs/46681675811) @6360f93 各80轨迹全完成/0 Gas/复演，经济结果一致，后者48采样轨迹真实四字节审计通过。49/50/51/52/53终26352/25792/23936/24128/25328A，初装3600/8384/10096/10112/10112A；53运行较51/52+1392/+1200，完整周期较紧凑盲−7536A。重复混合/交替记忆臂较采样盲+228/+168、较采样筛选+136/+196A；移相保持相同前缀/记忆/总价而净损364A/格。不调规则。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @bfeb2c0，源码 @0c44d7f，CI触发 @145b9e8。53/54/55同一活动根、同前缀/初装，slot12真实offer yield处外部审计干预forwarded四字节为保持/清零/反转，记录原始及有效记忆，复演同位置施加相同干预；八tape×两fee×三臂48轨迹。无资源/程序/世界动作变更，外部反事实非自主修改或无干预复演。预期清零取消后段筛选、反转使重复/互补移相表现逆转；完成此因果诊断即归档固定周期模型，转独立论证的能力经济任务族。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 直接记忆干预编译失败，最小修复复验
- [CI #46684039688](https://github.com/iFrankStudio/OCEE/actions/runs/46684039688) @145b9e8，native_exit=101，0轨迹。Rust E0502：整个world可变借用与仍有效的escrow只读借用冲突，非科学负结果。
- @f1ff901 仅将干预可变借用限制为两world各自独立organisms字段，保持同根/边界/干预值/环境/资源/判据不变。@02abca7 重触发同48轨迹；[协议补记](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @b943658。待原生，不提前归档或推断因果效应。G0 GO/G1,G2 NO-GO。


### 2026-12-01 — 直接记忆干预原生验收与固定周期模型归档
- [CI #46684790913](https://github.com/iFrankStudio/OCEE/actions/runs/46684790913) @02abca75fcf4ba033789033f80e52567b4aed14f，native/evidence 均成功，1/1原生（83.21s），[原始报告](https://github.com/iFrankStudio/OCEE/blob/research-evidence/s29-paid-price-02abca75fcf4ba033789033f80e52567b4aed14f-1/experiments/E001/evidence/s29-paid-price-report.txt)。48轨迹，三臂同根、每格安装632A；保持/清零/反转全周期净值15216/13824/12624A。清零取消第二周期查询；重复混合/交替与互补移相的保持/反转排序反转364A。复演含同位置外部干预，不是自主记忆编辑。旧编译失败日志亦核实。
- 归档固定周期模型，不再调预测规则。下一研究方向须独立论证能力经济任务族：先冻结真实任务需求、可复用产物的验证与付费契约、无能力及固定最优能力对照、全生命周期成本和有限付款池；先测能力复用的实际净价值，再决定是否实现自主构造。不得将研究者预设能力或任务奖励视为开放演化。G0 GO/G1,G2 NO-GO，正式E001未预注册。本次仅归档既有证据，无新增原生运行。


### 2026-12-02 — 独立可复用产物价值闸门
- 继 @7da6bf9 固定周期记忆归档，转内容完整性服务的可复用摘要产物，不再调预测规则。[协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @5be710e，源码 @1427a3a，CI触发 @d61ceeb。阶段A先测成本，无托管或奖励：八个nonce+content需求，实际付费安装/ReadBinary/计算/普通create-only Write，独立验证nonce||SHA256(content)，固定直接计算/匹配比较但重算sham/精确相等才复用上一真实摘要；256/4096B×四重复/成对/交替/唯一tape×三臂24轨迹。12000有限启动gas、128epoch窗口无再授予，实际费用、对象空间、真实续体缓存、显式需求发布复演；EqBytes目前长度无关计费，另记按长度保守影子费，续体字节不计入对象空间，不宣称物理CPU节省。研究者预设算法，非自主创造或盈利。
- 阶段B仅在全成本及计费敏感性支持时冻结并实现独立有限预承诺付款池、正确性/唯一性/当前内容绑定、同产物同价、真实耐久产物安装读写/失效成本、固定能力与无能力对照，再判断赚取资源自构造。阶段A尚未实现该支付契约，不以人工奖励制造优势；若不足即归档，不调价或时域。待原生；G0 GO/G1,G2 NO-GO。

### 2026-12-02 — 摘要复用成本闸门原生负结果
- [CI #46789881954](https://github.com/iFrankStudio/OCEE/actions/runs/46789881954) @d61ceeb37c31ca4ce6544c4aa6de04a361e52884，native/evidence均成功，1/1原生3.17s，24轨迹复演；原始报告与native日志独立核验。256B四tape复用相对直接计算全成本节省[94,16,-88,-88]A，4096B为[1774,976,-88,-88]A；合计+2508A。加入冻结的比较影子费后分别[-18,-96,-200,-200]与[-18,-816,-1880,-1880]A，八格全负，合计-5108A。相对同计算sham的优势不能替代紧凑直接基线。影子费非实际扣款，续体内存亦未计对象空间；当前结果不支持稳健回收。
- 按冻结协议关闭该摘要复用任务族，不进入阶段B付费契约，不调价格/长度/影子费追求正结果。后续独立论证其他可复用能力（优先避免重复读取或全量比较的真实需求与可验证产物，不能以免费可信标签替代付费验证），先做成本下界和对照。非自主创造或自维持证据。G0 GO/G1,G2 NO-GO，正式E001未预注册。本次仅验收既有原生证据，不触发新CI。


### 2026-12-02 — 独立不可变结构化快照预处理价值闸门
- 继 @6065d32 摘要复用影子成本负结果归档，不改原计费/奖励。新任务族：[协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @80a7a9f，源码 @f15b988，CI触发 @c866939。三个固定根均一次真实ReadBinary同公开不可变TLV源、保留同尺寸续体数据、逐次读nonce+tag需求并普通create-only Write独立正确nonce||value。0原始顺序TlvLookup/1真实付费TlvReorder但丢弃并直接查/2一次重排后普通算术+Slice定位。16/64行、1/8/24查询、两物理乱序、36轨迹；12000有限启动gas、128epoch内无补给，无托管/奖励/新原语。记录实际初装+运行费用/首查询费/空间、真实保留字节、显式需求复演，保留单次负例。
- 固定32B记录、稠密唯一tag及不可变性为受信夹具约束，非通用解析/源变更验证，续体内存未收费但三臂同尺寸；研究者提供算法，不能称自主创造或物理CPU收益。若全成本支持，下一闸门为真实耐久产物写读及源版本有偿绑定/失效拒绝，再决定支付契约；不使用免费可信标签或人为奖励。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 结构化预处理原生正收益与耐久产物版本绑定
- [CI #46795943109](https://github.com/iFrankStudio/OCEE/actions/runs/46795943109) @c866939，36/36原生完成/复演。两物理顺序同结果；1/8/24查询全成本16行原查452/1348/3396A、重排488/1006/2190A，64行原查764/3004/8124A、重排812/1330/2514A。净节约−36/+342/+1206与−48/+1674/+5610A，非人工奖励；一次真实源读取强基线，保留单次负例，不称自主构造或物理CPU收益。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @f50a259，源码 @1bcf345/@28e4846，CI触发 @f92f6b6。新增开发付费Read /sys/public-compose-version（真实公有对象u64 LE版本2A、缺失/owner/低资源验证），无新VM opcode/写权限。三臂续体原查/真实付费持久化原表并读回/真实持久化重排表并读回，均先读版本、一次源读取、每查询前实际付费版本比较；持久化臂Write后不转发原表、读回检查长度/绑定。16/64行×8/24查询×稳定/半程源版本7→8且内容变更×3臂24轨迹；同12000有限gas、128epoch内无补给、无托管奖励、实际费用/空间/正确前缀/显式源发布复演；变更组必须停止不产旧值，不能将停止算完整服务节省。源形状/不可ABA及仅任务边界更新为受信夹具约束，未验证并发原子新鲜度、跨重启或损坏恢复；旧产物仍在、尚无重建。若稳定收益及失效拒绝成立，再验有偿重建及独立有限付款协议。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 耐久产物原生正收益及版本触发有偿重建
- [CI #46796850021](https://github.com/iFrankStudio/OCEE/actions/runs/46796850021) @f92f6b6，24轨迹预期完成或fail-closed停止/复演。稳定16行8/24查询原查1526/3702、耐久重排1450/2763A，64行3182/8430 vs2087/3399A，净节约76/939/1095/5031A，计实际安装/写读/版本检查。全部变更组半程停、无过期输出；停止不算全服务收益。无自主算法创造/跨重启/并发新鲜度证据。
- [协议](./experiments/E001/DEV-S29-EARNED-CODE-REPLACEMENT.md) @7a3b1b7，源码 @ee94d79，CI触发 @9484918。原查续体/耐久原表/耐久重排三臂，每查询真实版本读，初始未绑定及不等时付费重读源、重构并继续同待处理任务；版本响应派生唯一create-only产物键，真实写后不转发表、读回绑定/长度，旧代对象保留全空间。16/64行×8/24查询×稳定/半程/每4项更新，36轨迹，内容所有值及物理顺序改变、版本单调、同12000有限初始gas/128epoch内无补给、无奖励/新原语。每代恰一次源读取及持久臂写读、所有查询正确完成、全费用/旧代空间/显式发布复演；保留频繁变更负例。受信源形状及任务边界更新，不称自主发现或自筹投资；若全服务收益成立，再独立冻结有限付款协议。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 重建高频变更资源拒绝与完整矩阵复验
- [CI #46797553887](https://github.com/iFrankStudio/OCEE/actions/runs/46797553887) @9484918 原生exit101，34格已输出，64行24查询EVERY4 mode1收到Gas，最后mode2未运行；不验收全矩阵。16行8查询HALF/EVERY4重排比原查多176A，16行24查询EVERY4多229A；64行8查询HALF节约334A，24查询HALF节约4270A。真实成本交叉。
- 保持世界、根、资源、时序、36格不变；仅审计器允许首次真实Gas作为截尾终点，记录失败费用、正确前缀、未产生后缀、实际代对象、全账本与复演；其他错误仍失败，完整臂仍须正常返回。Gas后不重试、不补给，不推断永久死亡；截尾费不得作为完整服务成本优势。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 有偿重建完整矩阵验收与有限查询支付契约
- [CI #46798512690](https://github.com/iFrankStudio/OCEE/actions/runs/46798512690) @ce82337，36唯一格/复演，35完整，64行24查询EVERY4耐久原表23项/Gas/11996A（失败tick16A）。重排12格全完成；对原查节省按稳定/半程/每4项：16×8 [53,-176,-176]、16×24 [916,687,-229]、64×8 [1073,334,334]、64×24 [5009,4270,1314]A；64×24 EVERY4存储21699 vs6858B。条件算力价值，不称综合资源/利润。
- [支付协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：独立opt-in有限买方托管≤8192A、1..24需求≤6代、普通create-only正确nonce+当前值才付款，同产物同价，不奖重构；实际源及需求绑定、独立扫描、账本/复演，重复/错值/未来/低Gas不付款。仅128 tick内，买方验证成本暂未计量、错写不可修复、非跨epoch持久收入。脚本契约与原矩阵回归待原生，下一阶段才冻结配对价格与有限流动性。G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 查询支付原生验收与有限资本生产经济
- [CI #46799209750](https://github.com/iFrankStudio/OCEE/actions/runs/46799209750) @c66dec2：支付契约1/1原生、2结算200A/19A费用/买方余1A/终1181A、过期/未来/重复/低Gas不付、复演；旧36格重建回归1/1原生成功。
- [阶段B2协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：不改原三根、世界或支付机制，16/64行×24查询×稳定/每4次更新×初始1500/12000A×同价80/200/320A×3臂=72轨迹。初装实费、真实逐项支付/买方预承诺1920/4800/7680A、发布由契约推进而非实验驱动、完整成本/净值/前缀/Gas/空间/账本/复演；128 tick内不再补资。价格为研究者固定情景而非市场发现，低价亏损与资本不足保留，不称自主投资、跨周期维持或买方盈利。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 有限资本生产原生验收与渐进投资
- [CI #46799989261](https://github.com/iFrankStudio/OCEE/actions/runs/46799989261) @80e9d1a：72唯一格，账本/复演全通过。1500A下64行重排六格均0结算/Gas/净-1500；稳定320A直接24项净-769，12000A重排24项净+4240；稳定200A高资本重排净+1360、直接-3649。16行稳定80A低资本重排24项净-884，直接17项净-1499；16行高频更新重排完整成本较直接多229A。64行高频更新320A高资本重排仍净-360。能力经济价值与建设流动性分离，非统一盈利。
- [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：固定原环境/价格/资本和24任务，直接0/立即重排2/同图永不重排3/前4真实结算后重排4，共96轨迹。初始读取原表，slot4同版本使用实际保留原表、不同版本实际重读，普通付费重排+写读，后续版本变化重建。记录首建设前真实收入、首建设写读tick费用、slot4余额、全部成本/空间/产出/账本复演；首建设成本覆盖仅是可支付性代理，资金混同不能称纯自筹，时机研究者冻结，未加入补资、VM原语或策略学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 渐进投资原生验收与耐久性成本消融
- [CI #46802051709](https://github.com/iFrankStudio/OCEE/actions/runs/46802051709) @194d4e3，96唯一格/账本复演。64行1500A稳定320A直接24项净-769、立即0项净-1500、同图不投23项净-1499、渐进4项净-1490；建设前余额650A、已收1280A、成功写入但写读相关成功tick603A（不含失败tick），未完成首建设后生产。高频同条件渐进4项/无成功建设写入。16行稳定高资本或低资本200/320A渐进较同图不投+850A，但较立即-502A。停止固定时机调参。
- [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：保持原24格环境及价格/资本，直接0/立即续体重排5/同图续体永不重排6/第4项后续体重排7，共96；移除耐久写读，实际重排字节保留续体，仍每项付费版本验证、变化重读；审计真实字节/无产物对象/账本复演，比较历史同格耐久臂全成本及完成数，根安装差计入。续体未计对象空间、不可据此宣称耐久或跨重启资产。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 耐久消融原生验收与紧凑位置索引
- [CI #46802780352](https://github.com/iFrankStudio/OCEE/actions/runs/46802780352) @bd310bb，96唯一格/账本复演。64行1500A/320A稳定直接/立即续体/渐进续体净-769/+4841/+3571A（均24项），高频直接12项净-1497、立即/渐进续体24项净+2606/+1593；耐久渐进对应4项净-1490/-1470。即时续体64行低资本稳定200A亦24项净+1961。耐久化与根安装构成成本屏障，非持久能力证据。
- [B5协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：同24格、直接0/即时续体重排5/实际原表构建紧凑位置索引续体8/付费耐久索引9，96轨迹。逐行普通算术/ByteAt/ReplaceByte、按实际tag写物理行号，不利用预设排列公式，不新增原语。每代9+rows字节索引付费写读与版本绑定，原表仍在续体，按索引普通Slice生产；审计真实索引/产出/账本复演，保留失败。根安装及构造循环成本计入，续体原表不收费，未验证重启恢复或整体耐久，待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 紧凑索引原生负结果与生产后保存/续体丢失干预
- [CI #46820216797](https://github.com/iFrankStudio/OCEE/actions/runs/46820216797) @4ca2ba0：96格原生通过。64行1500A两索引臂全部0项/净-1500；12000A稳定全成本直接8449/续体重排2839/续体索引3820/耐久索引4009A，高频9354/5074/10230/10764。16行稳定耐久索引3003A vs续体重排2515A；高频4758 vs3160A。静态计费：索引逐行9指令+2终结器+ceil(rows/16) A/行，16/64行192/960A（不含初始/出口），TlvReorder 66/261A；构建成本抵消小对象优势。归档紧凑索引，不加专用opcode。
- [B6协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：同16/64行、1500/12000A、80/200/320A，稳定/第12结算后更新，72轨迹；12+12项、直接续体重排/同图不保存/第12项完成后付费保存。显式清除续体/反馈/返回值（同根、对象、资金、买方、时钟不变），新运行先按实际版本读键，缺失才付费重建；匹配版本读取实际耐久字节，变更不接受旧版。分阶段费用、真实收入、缓存命中、源读/写及账本复演，第一阶段Gas则不进入第二。保存时机研究者冻结、非主动恢复、混同资金、不称纯自筹或物理崩溃恢复，第二阶段末保存成本仍计入。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 生产后保存原生验收与重复恢复回收边界
- [CI #46820927881](https://github.com/iFrankStudio/OCEE/actions/runs/46820927881) @8dd2652：72唯一格/复演通过；16/64行稳定完整服务同图保存首期增81/273A、次期节62/236A，生命周期仍多19/37A；对紧凑无保存根多314/333A。源变化时保存对同图不保存多162/546A。64行1500A/80A两同图臂12项截尾，紧凑根24项；保存没有流动性救援。真实续体清除后命中且继续付费产出成立，不称全生命周期优势。
- [B7协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：固定总24需求、4段×6任务、3次续体清除；源稳定/每两段变化/每段变化，同16/64行、1500/12000A、80/200/320A及紧凑重排/同图不存/同图保存，共108轨迹。已有图仅改段长常数，不新奖励/资源/世界规则，逐段审计命中、源读取、实际保存、费用、余额和复演，保留首次Gas及完整/截尾区分。重复恢复时机由研究者控制，最后保存成本照计，未计续体对象空间/买方验证成本，不称自主保存或真实崩溃。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 重复恢复原生有限正结果与资产可达性因果干预
- [CI #46822917000](https://github.com/iFrankStudio/OCEE/actions/runs/46822917000) @9a1341d：108唯一轨迹原生/复演。完整服务16/64行STABLE直接重建2920/4198、同图不存3289/4568、耐久3184/4132A；耐久对紧凑基线-264/+66A（节省），对同图+105/+436A。PAIRS耐久3327/4641（对紧凑多407/443A），EVERY_PHASE3613/5659（多693/1461A）。64行1500A/200A稳定耐久24项净+668 vs紧凑+602；低价80A低资本稳定耐久6项、紧凑12项，非救援。仅64行稳定3次复用通过经济门槛，保留反例。
- [B8协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：新哈希值/物理顺序夹具，16/64行、稳定/两段一变、1500/12000A、统一200A、24需求4段，紧凑0/同图不存1/保存2/同图保存且第一次续体清除时隔离已存资产3，共32轨迹。隔离只移动到无程序引用的自身键，保留所有字节与空间占用，无资金变化/新grant，失去原键后实际重读和再建。核查独立真实输出、命中、再写、每段/全费用、空间账本、复演；一次干预研究者控制，不称自主修复或跨系统崩溃。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 当前版本条件保存（独立并行诊断，非B8验收）
- B8 [CI #46826434426](https://github.com/iFrankStudio/OCEE/actions/runs/46826434426) @61660fa 仍在运行，本提交不宣称B8通过。B7证据已足以提出一个窄诊断：结算会同步发布下一需求/源，旧版本在保存时可能已失效；现有2A版本读可以避免明知过期仍保存，无需未来预测。
- B9 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：保持B7的36环境格（16/64行×三变化带×1500/12000A×80/200/320A），四臂紧凑0/同图付费观察但从不存1/同图付费观察总是存2/同图实际版本仍匹配才存3，共144轨迹。缺失键才观察当前源版本，与实际续体绑定完整字节比较；观察费/分支/根安装均计入，已存在产物不重复保存。无未来需求或带标签输入，无新opcode/资源/奖励。审计每段实际观察、过期、保存、命中、费用/账本/复演；保存时机/策略仍预设，不称自主学习或收益预测。最终段保存照计。B8未验收前不进入综合主张；G0 GO/G1,G2 NO-GO，待原生。


### 2026-12-02 — B8/B9验收、策略归档与跨epoch收入留存契约
- [B8 #46826434426](https://github.com/iFrankStudio/OCEE/actions/runs/46826434426) @61660fa，32唯一格全24项/复演；新数据稳定16/64行保存3184/4132A，隔离3327/4641A，实际资产不可达额外143/509A并真实重建再存；PAIRS同增量，64行隔离净-350A。因果证据成立但仅固定场景。
- [B9 #46826791034](https://github.com/iFrankStudio/OCEE/actions/runs/46826791034) @82cfdda，144唯一格通过；EVERY_PHASE完整服务条件存较同图总存省243/819A（16/64行），仍较紧凑重建多557/749A；稳定64行4209 vs紧凑4198A，原B7优势被策略成本抵消。归档条件保存，不继续调参。
- B10 opt-in跨epoch支付契约：沿用真实有限买方、同8192A/24需求/6代/128tick epoch界限，最多4epoch结算，新增可选earned_a字段（旧快照缺省None）；初次grant后A不再获补给，未花启动quota到期，花费先扣quota后扣earned，真实结算增加earned，旧单epoch契约不变。脚本验收跨epoch支付、失败支出/重复、到期后不付、无补给及复演；尚非自治生产或长期生存证据。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B10原生验收及纯收入跨周期生产
- [CI #46829704865](https://github.com/iFrankStudio/OCEE/actions/runs/46829704865) @809b08f：新旧支付契约各1/1原生，跨epoch结算200A、启动余14A失效、终earned189A/买方余100A，无后续grant/重复及到期不付/账本复演；旧单epoch结算200A/19A费用/买方余1A/终1181A回归通过。
- B11 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：沿用B7根、24需求/4段×6任务，真实NOOP跨128tick周期边界，之后同样显式清除续体；16/64行、稳定/每段变更、1500/12000A初次配额、80/200/320A价格、紧凑重建/同图不存/同图保存，共72轨迹。独立quota-first账本每tick审计，epoch1后所有VM及行动费用必须仅来自已赚A；记录启动失效、各段earned前后、正确前缀、资源拒绝、资产命中、空间/买方及复演。无新的补给或额外支付、未改根策略。周期空闲及复位由研究者预设，空闲本身免费、有限买方和任务，不能称无限生存。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B11纯收入生产验收及跨周期续体因果消融
- [CI #46858442294](https://github.com/iFrankStudio/OCEE/actions/runs/46858442294) @0ebad09：72唯一格原生/复演。64行1500A/200A稳定保存24项，earned段末824/1272/1720/2168A，后3段各+448A；紧凑重建1200/1449/1698/1947A。每段变更保存824/763/702/641A（各-61），虽24项不称持续增长。16行80A稳定保存24项终96A，两个重建臂18项，变化保存12项终0。64行80A各多截尾；启动配额到期消除高grant长期优势。有限契约、免费空闲、外部复位，不称自主生存。
- B12 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：保持B11的24环境格、24任务/4周期、无补给；原表扫描与续体重排各同根配对retain/clear，共96轨迹。每6笔真实结算后暂停调度并NOOP跨epoch；保留臂保留续体及反馈，清除臂只丢失运行状态。两臂同一结算端点（末笔写后、未执行后续return），不保存耐久产物，不比较与B11结束返回成本为等价。记录真实根hash、源读/版本读、完整费用、earned/quota/过期账本、正确前缀和复演。此为外部调度/丢失因果干预，未计续体内存与空闲成本。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B12续体消融验收与运行内存驻留计量
- [CI #46868026044](https://github.com/iFrankStudio/OCEE/actions/runs/46868026044) @aabecbe：96唯一轨迹原生/复演。64行稳定1500A/80A重排保留24项终earned426A（480/462/444/426逐段下降），清除6项终0；200A两者24项全费2819/4118A、终earned3306/2007A。16行稳定完整重排保留/清除2495/2840（节345），64行节1299；原表扫描完整稳定节141/501。EVERY_PHASE两根完整服务保留反多42A。保留续体免重建有条件经济价值，但内存和空闲免费，非跨维资源结论。
- B13 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：保持B12四根臂及环境16/64行、STABLE/EVERY_PHASE、1500/12000A、80/200A（64轨迹）。清除臂在空闲开始时清除而非结束时；无余额/已结算状态变化。逐tick实际寄存器值、awaiting转发值副本、反馈及返回值的逻辑载荷字节与各自序列化字节，分开统计活动后及空闲前驻留B·tick、暂停占用/峰值；与复演逐tick一致。无租金扣款或额外奖励，不将JSON大小视物理RAM；先用完整配对费用差/实际额外驻留B·tick推导不依赖任意租率的盈亏阈值，截尾单独。待原生后决定是否引入真实租金契约。G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B13驻留计量验收与真实空闲租金
- [CI #46870408372](https://github.com/iFrankStudio/OCEE/actions/runs/46870408372) @5006ed1：64唯一轨迹原生/复演。稳定200A重排16/64行暂停1369/4441逻辑B，额外空闲447663/1452207 B·tick，省345/1299A，影子临界101.01/117.24 A/KiB·128tick；计活动额外1449/6057 B·tick后略降。16行原查完整配对临界41.28。EVERY_PHASE完整配对保留反多42A且占空间，低价截尾不求临界。逻辑载荷非物理RAM，序列化另计。
- B14 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：opt-in空闲租金合同，统一64/128 A/KiB·128tick，预设于两个实测临界上下；仅外部NOOP在epoch grant之后真实按当下寄存器/转发/反馈/返回载荷扣A，分数余数跨tick/epoch保留，支付不足返回Gas不变租账且停止观察，不自动驱逐。保留旧契约。重排同根保留/空闲前清除、16/64行、稳定/每段变、1500A、80/200A、两租率，共32轨迹；独立积分/费用/earned账本、实际产出、失败区分、复演和旧carry回归。未计活动驻留、对象租金、物理RAM或未满1A余数，不称通用经济规则/自主租赁。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B14真实租金验收及续体冗余消融
- [CI #46873488981](https://github.com/iFrankStudio/OCEE/actions/runs/46873488981) @ea054b1：32唯一轨迹及carry契约回归通过。稳定200A重排16/64行64租率保留2713/3528 vs清除2840/4118（省127/590A），128租率2932/4237（多92/119A）；64行80A保留低/高租率18/12项租金拒绝，清除6项生产拒绝。每段变64行200A高租率保留18项、清除24项。实际租金反转成立；初次quota先付租导致总费用排序与终earned排序不总相同，不混淆。
- B15 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：VM resume在awaiting时仅以forwarded+feedback进入下一块，替换旧registers，故当前计量含可去冗余。opt-in在真实action反馈已存且awaiting成立时清除旧寄存器；不动forwarded/pc/loop计数/反馈/根，不清Exhausted切片，不改变默认VM和租率。B14同16环境格×三臂（原保留/紧凑保留/清除），48轨迹。同根成功active动作与实际结果逐前缀精确比较，独立驻留、租金、资源、复演及旧契约回归。紧凑属于研究者控制的宿主表示优化，非个体自创能力；不把逻辑载荷当物理RAM。待原生；G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B15续体去冗余验收及程序主动返回释放
- [CI #46911995830](https://github.com/iFrankStudio/OCEE/actions/runs/46911995830) @733e8df：48唯一轨迹/共同成功动作结果前缀/复演及旧carry契约通过。200A稳定16/64行暂停1369→641、4441→2177B；高租率紧凑保留2699/3514A vs原2932/4237、清除2840/4118，优势恢复。64行80A稳定低租率紧凑24项终191A vs原18项/清除6项；高租率18项租拒绝。频变200A高租率紧凑64行24项仍多于清除732A。仅宿主优化，非演化。
- B16 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：opt-in真实Return释放执行帧，保留返回值；下一次正常调度重新进入原根，旧行为默认不变。沿B14的16环境格，两臂24查询连续根/6查询返回根、共32轨迹；统一紧凑表示、租率、资金、付费需求。无实验者清除或重写根，显式普通调度暂停在每6笔已结算后（返回臂须实际执行并付费Return）。真实租金、4B返回值驻留、返回费用、源读取、结果/账本/复演。保留臂末笔写后仍awaiting，返回臂包含返回，端点差额透明计费。不称自主选择/调度，策略为预设，待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B16主动返回验收及基于现状的释放分支
- [CI #46917181833](https://github.com/iFrankStudio/OCEE/actions/runs/46917181833) @b5a863c：32唯一轨迹及旧carry回归。稳定200A连续16/64低租2597/3166、高租2699/3514A，固定返回2920/4198及2921/4199；频变连续2983/4505及3085/4850，返回省63/307及164/651A。真实返回4次80A、4B驻留，租0/1A。低价稳定64连续低/高24/18项，返回6项；频变低价未救援。固定策略互有优劣，不能称自主选择。
- B17 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：同图三策略（从不释放/每6结果释放/实际当前版本失配才释放），原16环境格加PAIRS混合带共72轨迹。每6笔成功写反馈后实际付费读版本，比较绑定，返回或再付费读取以形成正常yield；两分支均真实执行，外部仅在决策完成后暂停调度，无清除/资金干预，末段也执行决策。不知未来，不提供带标签；记录各段观察/变化/返回/暂停读、费用/租账/产出与复演。保留B16较强简单基线，不能只以同图对照声称经济优势；规则和机会仍预设，不称学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B17验收与B18非对齐环境强基线
- [CI #46918454008](https://github.com/iFrankStudio/OCEE/actions/runs/46918454008) @77176e1：72唯一轨迹/复演通过；PAIRS完整200A，64行低/高租条件3802/4016 vs同图保留3913/4236、同图返回4473/4474；16行3000/3055 vs3030/3113、3194/3195。STABLE及EVERY_PHASE比B16简单根更贵，64行80A稳定低租完成24→18；不能以同图优势替代强基线。固定当前版本分支非学习。
- B18：冻结原B17条件根不调参；与B16简单连续/6查询返回根同环境比较，PAIRS切换于已结算12项、EARLY于5/17、LATE于7/19（均在已有合法需求序列中，不改发布契约）；16/64行×三带×64/128租×200A收入×三臂=36轨迹。逐查询真实版本及源读取，当前失配基于最后已付需求和当前实际版本，非阶段预设标签。真实决策及租费计入，简单根无额外决策读；末段仍保持各自端点并透明报告。限定完整服务经济比较；若适应根不胜简单策略，归档而非继续微调。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — B18强基线否定及B19真实间歇需求契约
- [CI #46919526972](https://github.com/iFrankStudio/OCEE/actions/runs/46919526972) @4688855：36唯一轨迹全部24项/复演；12完整配对条件根全输简单连续根，额外57–305A。PAIRS64高租4016 vs3959；EARLY/LATE条件未发生释放，仍多付策略费用。归档B17条件释放，不再调参。保留真实收入跨周期、资产/续体因果、真实租费、主动返回等机制，非自主策略创造。
- B19 opt-in间歇需求契约：有限买方的私有非降序到达step（0..511），普通tick在行动前发布到期的最早未结算需求和真实版本源；首次前二者均不存在，间隔无offer，源保留最后已发布版本，结算移除offer，积压最早项下tick发布，期限512后撤offer。未发/过期/重复不付；不改旧即时契约、余额、费用、VM权限或grant。脚本验收跨周期到达4/128/500、读缺失、真实支付、过期不付、积压/提前写及复演，旧两支付契约回归。提前猜中create-only键仍可毒化（继承限制），不提供等待/唤醒机制或自动调度；待验收后测真实自主轮询/等待成本。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B19间歇需求契约验收与B20连续调度轮询基线
- [CI #46921640416](https://github.com/iFrankStudio/OCEE/actions/runs/46921640416) @ebd0efb：timed/carry/payment三个原生测试通过。timed收入200A、费用18A、启动失效143A、期限前earned189A、买方余100A，真实间隔/积压/提前及迟到不付/复演。仍未实现个体等待。
- B20 [协议](./experiments/E001/DEV-S29-TABLE-PAYMENT.md)：真实到达BURST（每128tick六项）/SPARSE（每20tick一项），STABLE/EVERY6版本、16/64行、80/200A价格、原表/重排，32轨迹，1500A启动，固定64租率但全程自主tick不人为NOOP。通用根每查询前实付费ReadBinary探测offer，缺失正常Return释放帧，下一tick正常重入；有offer走已有版本/源/查表/支付链。到512或首Gas，完成24项后仍正常轮询，不读取未来到达表；记录缺失探测、返回、源读、延迟、末笔后费用、真实收入/各epoch账本/复演。无新增指令/休眠调度/奖励；此为忙轮询基线，额外就绪读非最优，活动驻留仍不收费。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-02 — 真实间歇需求忙轮询原生验收
- [CI #46923526175](https://github.com/iFrankStudio/OCEE/actions/runs/46923526175) @2379395，native/evidence成功，1/1原生42.76s，32唯一轨迹复演；仅16行重排/200A/BURST两tape完成24项并至512，30首次Gas截尾，80A全部不完整。完整两格均费用6042/收入4800/终258A，逐epoch earned884/674/468/258A，无需求探测1901A、全部Return1020A、末次收入后709A（已含总费用）。全矩阵无需求探测15206/总80444A，截尾汇总非配对效应。SPARSE无完整格，不称永久死亡或正储备维持。
- [验收及下一因果问题](./experiments/E001/DEV-S29-TABLE-PAYMENT.md) @b18d6ff：先冻结通用程序请求等待的授权、条件/唤醒、真实驻留成本、失败与复演契约，保留原忙轮询及简单有界周期重试对照（若可行），不泄露未来需求或增加补给。未实现等待，无新增原生运行。G0 GO/G1,G2 NO-GO，正式E001未预注册。

### B21 — 有界本地等待开发契约（冻结，未实现）
- [B21协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：基于B20真实轮询损耗，先冻结仅模拟世界活动VM可请求的有界本地存在/定时等待。注册2A，逐等待调度tick实付1A加含等待描述符的逻辑驻留租费，先支付后检查当前条件；唤醒单独tick，次tick续跑并实读，不暴露未来事件、无补给或隐式休眠。先B21a原生授权/边界/拒绝/复演与旧契约回归，再原B20 32格×忙轮询/8tick定时/64tick条件三臂（96），同512期限及首Gas截尾。未实现/未运行；固定策略、非学习，G0 GO/G1,G2 NO-GO。


### B21a — 有界等待内核候选实现（待原生）
- 新增活动VM WaitLocal、快照等待记录、统一公开Read白名单、实付注册与等待tick、整数驻留余数及延后反馈，旧默认快照字段省略；/self动态所有权不能无存在性泄漏授权，故本版拒绝全部/self等待（修订见B21协议）。等待中仅允许显式、事务化的成功root CAS外部干预，其余驱动tick拒绝不推进。定向CI验证关键契约与旧支付回归，未验收，未执行B21b；G0 GO/G1,G2 NO-GO。


### B21a 第一轮原生与兼容修正
- [CI #47009263749](https://github.com/iFrankStudio/OCEE/actions/runs/47009263749) @5310ac5：等待契约1/1（0.07s）、旧支付/携带/时序3/3（0.42s）通过；workspace编译在S28诊断的穷尽Action匹配E0004失败，保留红结果。补诊断分支，不改S28行为；防错误actor调度绕过等待费，补真实先前结算供资、511唤醒/512普通读失效、禁用时拒绝，重跑关键契约、workspace编译与B20原生基线。待验收，不运行B21b。


### B21a 原生验收与B21b生产矩阵
- [CI #47013742323](https://github.com/iFrankStudio/OCEE/actions/runs/47013742323) @e85fcef 全绿：等待2/2、旧表契约3/3、workspace编译、B20原生1/1（74.88s）32轨迹，完整两格仍6042A费用/4800A收入/258A终储备；511 Ready/512读失效确认。
- [B21b](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md) 冻结96轨迹实现：原B20忙轮询、仅缺失分支8tick定时/64tick条件等待，后真实Return及重入。仅传递仍存活的计数4B，实际租费含52B描述符及key，观察者独立计量；保留账本、付款、失败类型、延迟及复演。CI待验收，未称新突破，G0 GO/G1,G2 NO-GO。


### B21b 原生验收与B22等待状态保留消融
- [CI #47014427697](https://github.com/iFrankStudio/OCEE/actions/runs/47014427697) @8c34f1b：96唯一轨迹复演，原生1/1 224.36s。忙轮询/定时/条件全24且到512为2/6/6；条件相对忙轮询完成数16胜14平2负，相对定时6胜26平0负。16行重排BURST200完整三臂6042/4266/3799A，末储备258/1938/2305A，总延迟348/498/390；条件6完整格相对定时省466–467A，后3epoch earned均逐期增长。全SPARSE与80A均截尾，非普遍自维持；64原表BURST200条件少1付款。两版本tape结果相同且反复重建，非独立环境变化证据。
- B22 [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：SPARSE64/200条件仅2付款却3源读取，测试反复重建的因果代价。32格×原条件释放/条件保留（64），同等待费、键、期限，保留实际binding/table/count，唤醒经普通有界header实读版本；重试计入256循环界，断言不因界Return。实际驻留含表及绑定，独立检验付费租费/账本/输出/复演；固定策略非学习，CI待验收，G0 GO/G1,G2 NO-GO。


### B22原生验收与B23两阶段等待
- [CI #47019776415](https://github.com/iFrankStudio/OCEE/actions/runs/47019776415) @33515e9：64唯一轨迹复演，原生124.16s；释放/保留完整6/12，付款数17胜15平0负。首次6个SPARSE200完整格；stable64重排SPARSE释放2付款3源读，保留24付款1源读，费用4342A、终1958A、租376A、逐epoch900/1367/1713/1958。BURST完整稳定三格保留省96/300/959A，EVERY6反多84/84/376A；80A仍全截尾、64原表未完整，非普遍维持。
- [B23](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md) 冻结96轨迹：原释放/保留强对照及16tick保留条件等待，真实Timeout后丢弃表和绑定并二次64tick条件等待、Return，Ready仍实读offer/version。参数由开发时序启发、非盲测；无新资源或原语，计真实第二请求与驻留费，观察者核验状态、费用、付款及复演。待原生，G0 GO/G1,G2 NO-GO。


### B23归档与B24新时序迁移
- [CI #47021229541](https://github.com/iFrankStudio/OCEE/actions/runs/47021229541) @88852a8：96唯一复演，193.72s。释放/保留/两阶段完整6/12/11；两阶段对保留完成数0胜20平12负，完整共11格10格成本高112–1202A，唯一省133A格仍不如释放。64重排EVERY6稀疏保留24、两阶段18。无完整配对同时优于两强对照，按冻结规则归档、不扫阈值。
- [B24](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md) 新时序迁移64轨迹：不修改B22两根，JITTER/CLUSTER新到达、STABLE/IRREGULAR新版本边界，16/64×原表/重排×80/200，原费用/资源/512界。新tape研究者固定、非随机独立盲测；检验完成、同完整配对费用、实际读/租/账本与复演。待原生，G0 GO/G1,G2 NO-GO。


### B24迁移验收与B25实际请求复用
- [CI #47022754427](https://github.com/iFrankStudio/OCEE/actions/runs/47022754427) @aa28587：64唯一复演，84.80s；释放/保留完整5/10，完成数20胜12平0负，5完整配对均省346–1161A且延迟下降。64稳定重排JITTER/CLUSTER保留24/24，释放2/9；不规则更新保留19/22，仍未完整；80A及64原表全未完整。固定策略在新研究者时序迁移，不是盲测/自主演化。
- [B25](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md) 64匹配：B24原保留vs真实首次offer反馈经实际版本/源读取后直接进入原生产，消除二次读，不改世界/付费/校验；仅在当前有序buyer契约适用。计实际安装、读/版本/源/写整slice费、失败block/pc、租费及复演，低价和频繁变更归因。待原生，G0 GO/G1,G2 NO-GO。


### B25验收与B26资源边界诊断
- [CI #47038082508](https://github.com/iFrankStudio/OCEE/actions/runs/47038082508) @f056c0b：64唯一复演，96.71s；完整10/10，完成2胜30平0负，10完整配对省38–83A、总延迟减21或47tick；64不规则重排200仍19/22，均table_prepare pc4首拒；原表多hash pc2；部分低价等待拒付。接受有限工程优化，不宣称新生存区间。
- [B26](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md) 冻结64轨迹诊断：B25重排根不变，16/64×两时序×两版本×80/120/160/200×1500/3000初始A；无后续补助，原1500端点复现。分别核验价格与启动流动性、首拒action/block/pc及前后余额、每epoch起止/最小边界储备、实际收益及复演。外生高额度不算个体适应，未取得原生结果，G0 GO/G1,G2 NO-GO。


### B26验收与B27a通用等步长搜索契约
- [CI #47038814138](https://github.com/iFrankStudio/OCEE/actions/runs/47038814138) @472f139：64唯一复演145.57s；1500额度80/120/160/200完整0/6/6/6，3000为1/6/7/8（各8）；全后3epoch严格增长两额度均0/0/3/6。64不规则200高额度24/24但JITTER储备1400/1319/1252/621，CLUSTER1800/1997/1735/1355；初始资本与经营成本皆制约，非普遍维持。停止额度/价格调参。
- B27a [契约](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：B5索引构建昂贵、B25/B26原表扫描及大表重排首拒。新增纯VM通用FindByteStrided（显式start/stride/count/wanted，绝对首匹配或MAX，1..1024、溢出/边界检查，每探测1A加1固定，全部探测），非buyer/TLV专用，旧语义/费用不变。原生任意字节、拒绝、复演、TLV回归及workspace门禁后才做B27b实际产出；研究者扩展非个体自主发明。待原生，G0 GO/G1,G2 NO-GO。


### B27a验收与B27b等步长生产对照
- [CI #47040162082](https://github.com/iFrankStudio/OCEE/actions/runs/47040162082) @295c93b：新增契约1/1、TLV回归3/3、workspace编译通过；真实逐探测费用、边界/类型、首命中/缺失及恢复复演验证。尚非生产收益证据。
- B27b [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：32环境×B25原表扫描/重排/新原表等步长（96），1500启动、80/120/160/200，实际请求tag与源bytes，固定记录形状来自契约、缺失MAX切片故障，未推断fixture排列；仅hash块改动，逐探测付费、保留原状态租费、实际结算和复演。按完整配对费用/完成数/后三周期严格净增长区分收益，非自我发明。待原生，G0 GO/G1,G2 NO-GO。


### B27b验收与B28版本内分阶段投资
- [CI #47040742008](https://github.com/iFrankStudio/OCEE/actions/runs/47040742008) @e881824：96唯一复演232.26s。原表/重排/等步长完整8/18/14，后三epoch严格增长1/9/5，付款341/600/570。等步长改善原表但整体不及重排，64稳定200完整配对多1255A；不规则16省33A，64不规则仍截尾。保留原语，不作通用替代。
- B28 [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：16环境×立即重排/等步长/本版本4次实际付款后第5请求重排/同图25阈值sham（64）。实读版本重置本地计数，真实成功反馈递增，额外5B驻留付费；实际重排、原生产/账本/复演，不用未来tape。阈值按原语成本研究者固定、非学习，不扫描调参；须对两强基线比较。待原生，G0 GO/G1,G2 NO-GO。


### B28归档与B29等总预算收入时序诊断
- [CI #47042150634](https://github.com/iFrankStudio/OCEE/actions/runs/47042150634) @e57d79d：64唯一复演222.17s；立即重排/等步长/分阶段/sham完整12/10/12/10，后三epoch严格增长9/5/9/5，付款346/347/322/317。分阶段全部12共同完整格比立即重排贵347–539A；64不规则200仅8/12 vs19/22，归档、不扫阈值。无自主决策优势。
- B29 [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B25重排根，16环境×平价/先高后低/先低后高/交替高低（64）；均价160/200，各12个±80付款，总预算3840/4800不变、1500启动、无后续补助。实际付款前缀、真实费用/到期/首次拒绝/复演；高低顺序是研究者外生诊断，非自主获利或未来价格感知。待原生，G0 GO/G1,G2 NO-GO。


### B29验收与B30a已发布任务选择契约
- [CI #47044053659](https://github.com/iFrankStudio/OCEE/actions/runs/47044053659) @ff168c8：64唯一复演158.19s；平价/先高/先低/交替完整12/12/11/12，付款346/371/292/351；高先对低先5胜11平0负。64稳定JITTER160高先24、低先10；64不规则160两时序高先19/19、低先3/3，200为22/23 vs4/8，无完整。共同完整同费用和末储备；后期余额下降不等价死亡。等潜在收入非等流动性，仍无自主选择。
- B30a [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：opt-in同最早未清版本、至多两个实际已到且未付任务，普通FIFO头仍可用；2A付费菜单含版本、nonce/tag/实际报价，不给未来。普通正确写入任一可选项实付、下一tick重发布，原账本/期限/租费不变；旧FIFO默认不变。脚本契约验证非FIFO、限额/未来/版本隔离、重复/逾期/低资源及复演，旧契约回归，未验收、非自主策略，G0 GO/G1,G2 NO-GO。


### B30a验收与B30b实际VM任务选择
- [CI #47044741677](https://github.com/iFrankStudio/OCEE/actions/runs/47044741677) @1ba26bb：选择契约1/1（实付720、费用42、到期116、储备712、非FIFO 1,2,0,3复演），旧timed/carry各1/1，workspace编译绿。脚本证据非自主选择。
- B30b [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：16环境×原FIFO/同图付费菜单固定首项/同图真实高价优先（48），同选择世界、1500启动、160/200均价低高交替、总预算不变。VM真实比较u16报价并转发实际nonce/tag到原版本与生产，观察者独立未付集合校验菜单、选择、付款、租费、账本与复演；比两对照净收益，研究者固定规则非学习，待原生，G0 GO/G1,G2 NO-GO。


### B30b归档与B31流动性临界机制挑战
- [CI #47048912691](https://github.com/iFrankStudio/OCEE/actions/runs/47048912691) @111e92e：48唯一复演222.43s；FIFO/菜单首项/高价完整12/12/12，后三epoch严格增长10/7/7，付款346/300/300。高价真实第二项36次，但16配对与菜单首项完成/截尾/费用/末储备完全相同；12共同完整比FIFO多654–968A，64不规则两菜单均仅3付款。执行选择成立，净效益未成立，归档不调费率/比较器。
- B31 [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：三根不变、CLUSTER首对同到、16/64×两版本×1200/1500启动×首对1/399或399/1、后22项均200，4800总预算（48）。单一20%启动压力和首对极端价差是外生机制反事实、非盲测/调阈；真实菜单、实际选择和付款前后余额/时间、首对/epoch最小边界储备、账本复演。对等菜单与强FIFO均比较，若无收益不再扫价或额度。待原生，G0 GO/G1,G2 NO-GO。


### B30b事后付款前缀审计（B31运行中）
- [付款前缀审计](./experiments/E001/DEV-S29-B30B-PAID-PREFIX-AUDIT.md)：由已验收48条记录独立重算，同菜单16配对实际36次第二项付款各只造成1次结算的160A累计毛收入优势，下一次结算归零；所有配对截尾/末账本/epoch储备相同。不是新原生结果，不把毛收入等同可支配储备。
- B31原生仍以提交2278e0c及[CI #47049865847](https://github.com/iFrankStudio/OCEE/actions/runs/47049865847)为准；本提交仅文档审计，不触发新实验、不改冻结夹具。下轮必须先核对此run最终结果。


### B31验收归档与B32a收益资助可执行工具修订
- [CI #47049865847](https://github.com/iFrankStudio/OCEE/actions/runs/47049865847) @2278e0c：48唯一复演205.09s。FIFO/菜单首/高价完整12/10/10，付款360/256/256；实际第二项18，但16菜单对照完成/截尾/费用/末储备相同。首低16/1200最低225→465A、64/1500 201→599A，无额外生产；64/1200菜单首付前均Gas，FIFO稳定24、不规则14。关闭固定价格优先、不扫参。
- B32a [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：回到真实有限transform付款契约；旧小摘要工具重复SHA，实际个体用已有RewriteOp改为复用digest切片，真实写版本、EXEC验证、CAS注册、用实际输出第二次结算。先付200/1000×输入16/255×保留/修订（8），32后零新额度、仅既得收入，真实计费/账本/复演。冗余及修订假说为研究者构造，非自发发明，工具非活动root自改，待原生，G0 GO/G1,G2 NO-GO。


### B32a验收与B32b实际注册工具复用回本
- [CI #47058854042](https://github.com/iFrankStudio/OCEE/actions/runs/47058854042) @6741309：8唯一复演1.04s。首200四轨均截尾，修订均实读后rewrite Gas；首1000两尺寸均完成2，修订真实写入、EXEC验证、CAS采用并生产，32后零补助。16/255调用省8/23A但总费多241/226A，未回本；工具非活动root，研究者假说。
- B32b [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：两根完成第二付费后真读注册hash，22次有界后续实际EXEC/校验/付款；64/128B小数字输入、首1000余23×300、7900预承诺、原256启动与32后零额度，4轨。逐结算配对累积成本含修改及验证，保留首拒、实际注册复用及复演；明确人为冗余基线和新开发负载，非自主发现或普遍回本。待原生，G0 GO/G1,G2 NO-GO。


### B32b验收与B32c验证费用消融
- [CI #47062258033](https://github.com/iFrankStudio/OCEE/actions/runs/47062258033) @858857d：4唯一复演6.36s；64B双方24付/23 EXEC/真读注册1，安装869A；总费7158/7154，末储备892/896（低于首付1000），第24项才回本4A，慢3tick；128B保留13、修订11截尾，共同第11项费3740/3839，未回本。人为冗余基线，非普遍自强化。
- B32c [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：原负载及预算不变，64/128×旧保留/真实修订/初始已高效×每次验证/首验后复用（12），仅删后续重复SHA与比较、保留实际EXEC/真实输出/独立买方验证；初始高效真实安装计费。分离改写成本、重复校验和先验高效工具上界，不把单样本当任意修改安全证明，不扫参。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32c 验收：验证成本、修改回收与下一机制边界
- [原生 CI #47062932441](https://github.com/iFrankStudio/OCEE/actions/runs/47062932441) @83ceedf：1/1 (24.92s)，12唯一轨迹复演；[原始证据与独立匹配前缀审计](./experiments/E001/evidence/B32c-earned-verification-native.txt)。64B六臂均完成24；逐次验证改为一次验证分别节308运行A、2安装A。一次验证keep/revise/efficient-genesis终earned1200/1204/1453（32时1000），含安装总费7717/7713/7465A；修改到第24次结算才首次回收，相对直接高效工具仍多248A。128B逐次13/11/17项，一次18/18/24项；一次修改第18次匹配结算省6A但下一次均资源截尾、终earned4、总运行费6246A；高效初始工具终401A，仍消耗储备。
- 停止在该夹具调价和验证成本调参。买方每项独立正确性核验未撤除，候选本身已知正确，不能推导一般单样本验证有效；有限固定任务、诊断性启动收入、研究者指定修改仍限制科学主张。
- [B32d 拟议协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：以原64B任务/价格/资源为固定背景，研究者构造首个验证样本正确而后续错误的有界纯工具候选，对照正确候选及逐次/一次验证；保持独立买方验证不变，记录拒绝、错误写入、实际收入、截尾、注册表状态及复演。先确认错误夹具，再实现和运行；不预设恢复，不改生产契约。当前仅协议，未实现或运行。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32d 故障候选对照实现（待验收）
- [实施冻结](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定64B、24需求、7900A买方、256A启动额度及32后零grant。两种候选均从同一带故障夹具寄存器的旧工具付费单节点改写；正确候选复制实际摘要，错误候选复制第一次验证样本摘要。先在独立世界执行两样本确认夹具，再对照逐次/一次验证四轨迹，保持买方验证/普通写入/资源契约不变。区分错误返回、错误对象零收入、后续冲突及控制器终止；完整账本与复演。研究者指定错误，不是自主变异；未加入恢复机制。
- [原生 CI #47065763483](https://github.com/iFrankStudio/OCEE/actions/runs/47065763483) @cae22ae 运行中，尚无验收数据。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32d 原生验收与 B32e 付费回退
- [B32d CI #47065763483](https://github.com/iFrankStudio/OCEE/actions/runs/47065763483) @cae22ae，1/1 (5.98s)，4唯一轨迹复演；[证据](./experiments/E001/evidence/B32d-earned-fault-native.txt)。正确逐次/一次验证24/24项，终781/1089A；错误两臂均2项，第40tick首次错误，逐次无错误写/终453A，一次真实错误对象零收入、44tick冲突/终129A，运行额外324A。两者错误候选仍注册v1，买方未对错误付费。检测不等于恢复。
- [B32e协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同固定64B故障夹具，正确/错误×回退禁用/启用，均逐次验证、同图仅开关不同。实际错误时付费运行保留旧工具、独立验证同输入、普通CAS v1→2、用真实输出恢复当前任务，后续续体持有旧hash。零后续grant、不修改买方或已有错误对象；报告实际结算恢复和资金截尾，不以CAS即成功。旧hash/纠错策略由研究者赋予，非通用自主学习，CAS后未再读注册表。 [CI #47068533283](https://github.com/iFrankStudio/OCEE/actions/runs/47068533283) @b787423 运行中，待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32e 真实付费恢复验收与 B32f 恢复后的验证成本
- [B32e CI #47068533283](https://github.com/iFrankStudio/OCEE/actions/runs/47068533283) @b787423，1/1 (7.68s)，4唯一轨迹复演；[原始证据](./experiments/E001/evidence/B32e-earned-rollback-native.txt)。正确两臂24项/终781A；错误禁回退2项/终451A，启用回退第40tick错误、42真实CAS v1→2、43恢复结算、24项全部完成/终384A，22次旧工具EXEC、无错误写/32后无grant。第3结算后524A至第24结算402A，仍消耗储备；根安装1031A，较B32d多155A。有限真实恢复，非一般自我维持；旧hash与规则预设，CAS后续体持hash未重新读注册表。
- [B32f协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：保持任务与资源不变，四轨迹正确/错误×始终验证/仅已知旧hash后续免重复参考验证，均允许回退。同图同hash比较开销、首次验证与回退前验证不变、新候选始终验证、买方独立核验不变。对照完整成本及恢复后储备斜率，若选择门开销抵消节省则保留负结论；已知正确旧工具是特定夹具，非hash普遍正确性证明。 [CI #47070341576](https://github.com/iFrankStudio/OCEE/actions/runs/47070341576) @173fcd7 待原生，含B32e回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32f 有限恢复后资源增长与 B32g 二次纠错改写
- [B32f CI #47070341576](https://github.com/iFrankStudio/OCEE/actions/runs/47070341576) @173fcd7，原生1/1 (11.39s)，4唯一轨迹复演，B32e回归1/1 (9.09s)；[证据](./experiments/E001/evidence/B32f-earned-recovery-verification-native.txt)。错误逐次18项/终16A，选择验证24项/终544A，回退后第3至24结算516→562A；相较B32e完整错误恢复运行节160A、含安装节105A。正常路径反多154运行A及55安装A。整体启动后1000→544A，不是长期净增长；旧工具可信为夹具先验。
- [B32g协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B32e资源/任务/逐次验证，正确或错误初始候选×回退或二次付费改写。错误时读真实失败版本、单节点改写、计算内容hash、写不可变新版本、实际EXEC与独立验证、CAS、正常结算；不注入预期hash/补资，不更改买方。修复规则研究者指定，不称自主发现；保留Gas截尾/孤立版本和完整成本，对照真实回退，含B32e/f回归。[CI #47074058229](https://github.com/iFrankStudio/OCEE/actions/runs/47074058229) @1aac42e 运行中，待原生。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32g 修复可行但资金不足与 B32h 储备决策
- [B32g CI #47074058229](https://github.com/iFrankStudio/OCEE/actions/runs/47074058229) @1aac42e 原生1/1 (8.64s)，4唯一轨迹复演，B32f/e回归通过；[证据](./experiments/E001/evidence/B32g-earned-candidate-repair-native.txt)。正确两臂24项/终781A/安装1147A。错误回退24项/终384A；二次改写真读写与EXEC、44tick真实CAS v1→2，但下一正确产物emit Gas，仅2项/终10A，保留已修复版本。修复代码成功不等于生产恢复。
- [B32h协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定任务、逐次验证及后续零grant，首收入1000/1280A（买方7900/8180A），正确/错误候选×固定回退/固定修复/储备门，共12轨迹。真实错误后各臂付费读取资源状态并比较，储备门700A以下回退、否则修复；门槛是研究者指定的诊断假设，非已知最小成本或自主学习。不改买方，不注入hash，审计实际选择、费用、结算、版本和复演；对照固定策略，不事后调门槛。[CI #47087924642](https://github.com/iFrankStudio/OCEE/actions/runs/47087924642) @41f6a7e 运行中，含B32g回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32h 资源感知决策验收与 B32i 旧版本可用性干预
- [B32h CI #47087924642](https://github.com/iFrankStudio/OCEE/actions/runs/47087924642) @41f6a7e，原生1/1 (33.31s)，12唯一轨迹复演，B32g回归通过；[证据](./experiments/E001/evidence/B32h-earned-recovery-reserve-native.txt)。错误候选低/高储备449/729A，固定回退24/24项、终321/601A；固定修复2/24项、终11/576A；储备门24/24项、终319/575A。高储备修复实际恢复生产，但完整成本仍高于回退，门槛无净优势；停止固定门槛调参。
- [B32i协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定64B、错误候选、首收入1280A、后续300A、零补给及逐次验证，回退/修复×旧工具可用/隔离四轨迹。第二次成功结算后移走旧版本至隔离键，保留所有字节、所有权、空间占用、余额与注册表，复演同步干预。记录旧hash EXEC实际NotFound或二次改写恢复、账本和复演；选择固定，非自治失效切换；非物理删除。[CI #47095210339](https://github.com/iFrankStudio/OCEE/actions/runs/47095210339) @1c164fc 运行中，含B32h回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32i 版本可用性因果验收与 B32j 反馈驱动切换
- [B32i CI #47095210339](https://github.com/iFrankStudio/OCEE/actions/runs/47095210339) @1c164fc，原生1/1 (8.99s)，4唯一轨迹复演，B32h回归1/1 (33.06s)；[证据](./experiments/E001/evidence/B32i-earned-recovery-version-loss-native.txt)。旧版本可用时回退/改写均24项、终664/639A；隔离38tick后回退EXEC 41tick NotFound，仅2项/终712A；改写仍24项/终639A/运行7691A，44tick CAS、45tick恢复结算，与可用臂完全相同。原对象仍隔离保留；证明特定可用性损失下改写有独立价值，非一般修复能力。
- [B32j协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B32i错误候选、资源和干预，两可用性条件×固定回退/固定改写/反馈切换六轨迹。新臂首先实际执行旧工具，Ok则验证回退，NotFound则用续体保留的失败候选hash执行付费改写；其他错误停止。无宿主选择、补资或oracle，记录真实失败、改写、结算、完整费用和复演。策略与修复规则研究者指定，非自主发现；[CI #47130546230](https://github.com/iFrankStudio/OCEE/actions/runs/47130546230) @b38a783 运行中，含B32i回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32j 反馈切换验收与 B32k 结构派生修复
- [B32j CI #47130546230](https://github.com/iFrankStudio/OCEE/actions/runs/47130546230) @b38a783，原生1/1 (17.39s)，6轨迹精确复演，B32i回归1/1 (10.48s)；[证据](./experiments/E001/evidence/B32j-earned-recovery-failover-native.txt)。旧版本可用/隔离：固定回退24/2项、终664/712A，固定改写24/24项、终639/639A，反馈切换24/24项、终665/608A。同反馈根，实际NotFound41后真实改写CAS45、46恢复结算；可用时CAS42。安装比固定多77A，隔离时比直接修复多31运行A。无错误写或新增grant，规则预设。
- [B32k协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：旧工具隔离、高资本、错误候选，真实摘要寄存器2/7×固定源2/结构派生源，共4轨迹。结构臂付费读取实际代码，通过现有JSON原语提取首条指令id并构造Slice操作数，不注入预期hash；固定源在布局7为语法有效但语义错误。继续执行真实改写、校验、CAS、结算及复演，保留资金截尾和错误修复拒绝。只覆盖首条指令为摘要生产者且单数字id、固定目标/切片形状，未自主定位任意错误或发明算法。[CI #47134669381](https://github.com/iFrankStudio/OCEE/actions/runs/47134669381) @f543020 运行中，含B32j回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32k 结构修复资金截尾与 B32l 生产优先融资
- [B32k CI #47134669381](https://github.com/iFrankStudio/OCEE/actions/runs/47134669381) @f543020，原生1/1 (4.98s)，4精确复演，B32j回归1/1 (14.76s)；[证据](./experiments/E001/evidence/B32k-earned-structural-repair-native.txt)。布局2固定修复24项/终470A，布局7固定修复2项/拒绝错误候选/终230A。结构修复两布局均真实构造并验证正确新程序，44tick CAS，下一emit Gas，仅2项/终1A；安装1198A vs1153A。结构泛化仅代码正确性，未达到生产恢复。
- [B32l协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B32k环境，两布局×立即结构修复/先真实结算一项再修复/只使用参考输出不修复，共6轨迹。利用现有付费验证已经计算的正确摘要，延期臂要求实际正额结算反馈，再读取下一真实任务和失败代码进行付费修复；循环界限21避免多消费任务。参考输出对照不修复错误注册表且后续仍执行/验证候选，不等同最优直接生产。无oracle、补资、放松买方或新原语，保留真实资金截尾，检验修复是否优于已存在的生产能力。[CI #47140236965](https://github.com/iFrankStudio/OCEE/actions/runs/47140236965) @7f6c659 运行中，含B32k回归。G0 GO/G1,G2 NO-GO。


### 2026-12-03 — B32l 延期修复验收与 B32m 直接生产反证对照
- [B32l CI #47140236965](https://github.com/iFrankStudio/OCEE/actions/runs/47140236965) @7f6c659 原生1/1 (9.04s)，6精确复演，B32k回归1/1 (3.38s)；[证据](./experiments/E001/evidence/B32l-earned-repair-financing-native.txt)。两布局经济性相同：立即修复2项/终1A；延期真实结算第3项41tick、46tick CAS、47tick恢复结算、24项/终386A/运行7944A/安装1363A；仅参考输出24项/终958A/运行7372A/安装1199A，保留错误注册表。延期修复比参考输出多572运行A及164安装A，验证器本身计算完整产物，尚无修复净生产价值。
- [B32m协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：两布局、同资源与错误候选、旧工具隔离，延期修复/持续EXEC加参考输出/首次真实错误后直接生产六轨迹。新臂实际正额结算后，以现有付费SHA256直接处理剩余21项，不再调用错误工具、不修复，不改买方与资金，审计2次候选EXEC、完整成本和复演。仍共享前两项与初始改写成本，非最优直接生产起点。若直接生产占优，结束本摘要修复系列的净价值论证，后续采用不生成完整答案的正确性信号，避免能力冗余。[CI #47142054972](https://github.com/iFrankStudio/OCEE/actions/runs/47142054972) @4fe773d 运行中，含B32l回归。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B32m 摘要修复系列收束与 B33a 非生成式验证边界
- [B32m CI #47142054972](https://github.com/iFrankStudio/OCEE/actions/runs/47142054972) @4fe773d 原生1/1 (12.60s)，6精确复演，B32l回归1/1 (10.26s)；[证据](./experiments/E001/evidence/B32m-earned-direct-fallback-native.txt)。两布局一致：延期修复/重复参考/直接生产均24项，终386/958/3006A，运行7944/7372/5324A，安装1363/1199/1376A。直接路径仅2次候选EXEC、余21项每项成本199A、收入300A；相对修复节2620运行A及2607含安装A。验证器已能生成完整产物，当前修复没有净生产价值。结束B32摘要修复系列，不调参；保留机制证据及负结果。
- [B33a协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：复用现有表买方、人工确定性16行数据、正确查找/固定首行错误工具×tag0/7四个宿主驱动预检。独立不可变验证器只对候选收据与预承诺摘要执行SHA256及相等判断，返回Bool而非产物；独立买方对真实写入结算，包括故意错误写入的零信用对照，复演精确。承诺目前由宿主传入，非自主控制器或真实付费观察；公开源仍可直接查找，不主张难以求解或工具必要。后续通过绑定offer/version的真实承诺读取和直接生产对照检验工具净价值，未新增世界规则或VM指令。[CI #47148171115](https://github.com/iFrankStudio/OCEE/actions/runs/47148171115) @2f62579 运行中。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33a 非生成式验证验收与 B33b 付费承诺观察
- [B33a CI #47148171115](https://github.com/iFrankStudio/OCEE/actions/runs/47148171115) @2f62579，原生1/1 (0.05s)，4精确复演；[证据](./experiments/E001/evidence/B33a-commitment-boundary-native.txt)。正确工具两tag均正确、29A；错误固定首行工具13A，tag0碰巧正确/tag7失败。Bool验证器25A，独立买方正确才付300A，错误零支付。承诺由宿主传入，非自主控制。
- [B33b协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：新增显式启用的有限FIFO表买方付费观察 `/sys/table-commitment`，只返回当前未结算任务nonce16+source version8+offer index8+收据摘要32；费用1..128A，测试8A。核对公开对象、版本、账本、期限与未结算状态；无产物字节、未来报价、候选查询、赠资或结算规则改变，旧模式默认不启用。两版本真实读取/结算、重复读、结束收费NotFound、旧模式不收费及精确复演测试。尚属宿主驱动契约验收，未实现自主控制器，公开源直接求解仍是必要对照。[CI #47148860622](https://github.com/iFrankStudio/OCEE/actions/runs/47148860622) @f312d09 运行中。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33b 付费承诺验收与 B33c 自主生产控制器
- [B33b CI #47148860622](https://github.com/iFrankStudio/OCEE/actions/runs/47148860622) @f312d09 原生1/1 (0.01s)，B33a回归1/1 (0.06s)；[证据](./experiments/E001/evidence/B33b-table-commitment-native.txt)。真实两版本7/8承诺读取各8A，独立正确收据各100A，旧模式未启用不收费、重复读、终止收费NotFound及精确复演/账本均通过。
- [B33c协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：两代16行源、6任务、首1000A后300A，四模式直接查找/正确工具/错误工具停机/错误后直接查找。VM真实读取offer、承诺、版本、源，核对nonce/index/version，检查候选收据哈希后普通写入及正额反馈，安装后无宿主动作注入；118tick启动，128后仅依靠收入，保留Gas截尾、完整成本与复演。直接查找为预设对照及预设恢复路径，不是学习或工具必要性证明。[CI #47150703392](https://github.com/iFrankStudio/OCEE/actions/runs/47150703392) @593b572 运行中，含B33b回归。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33c 自主生产验收与 B33d 版本绑定数据复用
- [B33c CI #47150703392](https://github.com/iFrankStudio/OCEE/actions/runs/47150703392) @593b572 原生1/1 (2.20s)，4精确复演，B33b回归通过；[证据](./experiments/E001/evidence/B33c-committed-production-native.txt)。直接/正确工具/错误停机/错误回退分别6/6/1/6项，运行1456/1966/596/2068A，终1514/950/804/832A；安装550/550/549/549A，128后无新鲜A。错误停机拒绝错误产物，回退处理4次错误，正确隔离工具多510运行A且无生产优势。
- [B33d协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B33c两代源、6项任务、价格及环境，直接查找两臂同状态形状，始终重读vs依据实际版本复用续体中的真实已付费源字节。每项均核对nonce/index/live version及承诺哈希，预期重读6次vs两代各1次；记录实际读取、结算余额、完整成本及复演。续体缓存非跨重启持久化，预设复用规则非自主学习。[CI #47154747933](https://github.com/iFrankStudio/OCEE/actions/runs/47154747933) @8095d32 运行中，含B33c回归。G0 GO/G1,G2 NO-GO。

### B33d 原生验收与全生命周期边界
- [CI #47154747933](https://github.com/iFrankStudio/OCEE/actions/runs/47154747933/job/144425576755) @8095d32：原生1/1 (2.03s)，B33c回归1/1 (3.33s)，6条轨迹精确复演。重读/复用均6付、2500A收入、681A安装；源读取6/2（槽0,3），运行1480/1412A，到期10840/10834A，终1499/1573A，无Gas截尾或不匹配。运行节68A，末储备差74A含6A到期差。与同run简单直接基线（550安装、1456运行、1514终储备）比较，复用安装加运行仍多87A，末储备优势不等于全生命周期成本优势。
- 下一诊断应固定现有控制策略，改变独立版本内重复次数并保留简单直接强对照，分别核算安装、运行、到期、真实收入与截尾；不通过调价或追加资源制造优势。此为待设计诊断，尚无新增原生实验。续体复用非持久信息资产、非学习。G0 GO/G1,G2 NO-GO，不进入正式E001。


### 2026-12-04 — B33e 信息复用全生命周期摊销诊断
- [B33e协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：沿用B33d已验收的版本复用及同状态重读、B33c简单直接三臂；固定两代源、每代3/6/12项（总6/12/24），仅调整循环上限，首1000A后300A、原始配额与到期不变，九轨迹。逐项检查真实读取、承诺、有效产物、结算、资源守恒及复演。比较相同完成量的安装+运行成本，分别报告到期和末储备，保留真实截尾。任务前缀为研究者选定，非学习或跨重启资产。 [CI #47248807238](https://github.com/iFrankStudio/OCEE/actions/runs/47248807238) @b01c43a 运行中，含B33c/d回归。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33e 生命周期净成本优势与 B33f 固定工作量版本周转
- [B33e CI #47248807238](https://github.com/iFrankStudio/OCEE/actions/runs/47248807238) @b01c43a 原生1/1 (13.33s)，9精确复演，B33d/c回归1/1 (1.68/2.78s)；[证据](./experiments/E001/evidence/B33e-committed-reuse-amortization-native.txt)。6/12/24项全部完成，简单直接安装550A、同态重读/复用681A；直接运行1456/2908/5812A，复用1412/2786/5534A，含安装净差+87/+9/-147A。两代各读一次，终储备优势另含配额到期差。有限24项出现净成本优势，非学习或持久资产。
- [B33f协议与实现](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定24项、同tag/产物字节、首1000后300A及7900A买方，固定控制器与配额，仅改变2/4/6版本（每代12/6/4项）；每代字节相同，隔离版本周转成本，不代表语义突变。三臂九轨迹，审计真实读取、验证、结算、完整费用与复演，保留截尾。 [CI #47259177922](https://github.com/iFrankStudio/OCEE/actions/runs/47259177922) @e9415cd 运行中，含B33e回归。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33f 周转验收与 B33g 六版本摊销边界
- [B33f CI #47259177922](https://github.com/iFrankStudio/OCEE/actions/runs/47259177922/job/144794087307) @e9415cd，原生1/1 (26.12s)，9轨迹精确复演，B33e回归1/1 (16.03s)；[证据](./experiments/E001/evidence/B33f-committed-reuse-turnover-native.txt)。2/4/6版本均24项，复用源读取2/4/6，运行5534/5566/5598A，安装681A；简单直接运行5812A、安装550A，故全成本分别节147/115/83A。同形重读运行5908/5906/5904A。复用终储备2851/2819/2787A，直接2558A，差额另含到期。版本标签变化而字节不变，不代表语义更新。
- B33g [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：维持买方至多6源限制，固定6版本与B33f相同源字节、tag序列前缀、费用及控制器，6/12/18任务（每版1/2/3项）×简单直接/同形重读/复用，9轨迹。24项B33f为已验收参照；按完整匹配安装+运行净差判定有无摊销，分别报告真实结算、到期及截尾。不调价/额度、不增加世界原语；任务长度与可获总收入共同变化，不把跨长度差当独立周转效应。未原生验收，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33g 盈亏边界验收与 B33h 语义更新消融
- [B33g CI #47261605262](https://github.com/iFrankStudio/OCEE/actions/runs/47261605262/job/144802133606) @f29ff8f，原生1/1 (13.04s)，9精确复演，B33f回归1/1 (22.21s)；[证据](./experiments/E001/evidence/B33g-committed-reuse-break-even-native.txt)。6版本6/12/18项全完成，直接运行1456/2908/4360A、安装550A；复用运行1476/2850/4224A、安装681A，全成本净节-151/-73/+5A；B33f 24项+83A。边界在每版2与3项之间，仅适用当前夹具；总任务数与潜在总收入联动，不称独立周转效应。
- B33h [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定24项/6版本/每版4项，原B33f相同字节与各代真实新字节两条件×简单直接/同形重读/版本绑定复用/仅检查缓存长度的故意陈旧消融，共8轨迹。三强臂不改控制器，消融仍真实逐任务读当前版本与承诺，不取消独立核验；预期相同字节可全部结算、语义变化第5项被拒绝且无错误写，记录实际费用与复演，不称容错恢复或自主学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33h 语义变化验收与 B33i 反馈刷新
- [B33h CI #47276537198](https://github.com/iFrankStudio/OCEE/actions/runs/47276537198/job/144851535845) @13d8df2，原生1/1 (14.02s)，8轨迹精确复演，B33g回归1/1 (9.94s)；[证据](./experiments/E001/evidence/B33h-committed-reuse-semantic-native.txt)。同字节/真实变化，直接、重读、版本绑定均24项，运行5812/5904/5598A，安装550/681/681A；版本绑定净节83A。故意陈旧臂同字节24项/读1/总成本6251A，真实变化仅4项/5承诺/读1/运行1143A，正常失败返回无错误写，非Gas。承诺检测不等于恢复。
- B33i [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同B33h两带×直接/版本绑定/陈旧停机/承诺失败刷新，8轨迹。新臂仅缓存命中时真实计算候选；哈希不符经普通源读、更新已观察版本及字节、原直接验证路径一次重试，不增加承诺、收入或宿主干预。比较完整全成本与强基线；预期内容不变读1，真实变化读6并完成24项，真实拒绝后的重算付费；保留截尾。固定恢复规则，不是自主发明或学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33i 刷新验收与 B33j 写入前验证的因果边界
- [B33i CI #47279811308](https://github.com/iFrankStudio/OCEE/actions/runs/47279811308/job/144862369334) @d665879，原生1/1 (21.13s)，8精确复演，B33h回归1/1 (21.51s)；[证据](./experiments/E001/evidence/B33i-committed-reuse-refresh-native.txt)。刷新同字节/变化均24项，读1/6，运行5520/6200A、安装761A；全成本6281/6961A，相比版本绑定6279A多2/682A，直接6362A。变化带相较陈旧停止4项真实恢复；不具普遍净价值，停止参数优化。
- B33j [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：固定B33i资源及两源带，直接/绑定/预验证刷新/延迟至买方反馈再刷新四臂8轨迹。延迟臂故意忽略实际拒绝摘要并正常create-only写，实际零信用反馈才重新读源、验证、用同键重试；预期错误写零收入、正确重试Conflict且旧产物保留。观察者核对真实错误写、正确重试与账本和复演。无新增权能，不宣称不可恢复于所有策略；待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33j 第一轮红灯与反馈 ABI 修正
- [CI #47281068790](https://github.com/iFrankStudio/OCEE/actions/runs/47281068790/job/144866516338) @ba556e8：编译成功，原生0/1 (18.35s)，已输出7条轨迹精确复演，末臂 mode8/变化在5839断言 InvalidCode != Ok，B33i回归未执行。[保留失败原证据](./experiments/E001/evidence/B33j-write-boundary-first-failure.txt)。不接受该轮为B33j结论。
- 根因：ActionResult.a_credited=0按既有serde契约省略，JsonFieldU32缺字段故障；拒绝摘要后实际错误写入的后续控制器不能以整数0读取可选字段。仅修正spec_credit为读取实际code=Ok，恢复分支此前已持真实摘要不匹配事实，独立观察者继续核验真实错误字节/零信用/正确重试Conflict/账本及复演。不称VM读取了零额字段，不改变世界、权限、产物或支付规则。原矩阵和回归重跑，未验收。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33j 验收与 B33k 有界修正结算契约
- [B33j CI #47285364482](https://github.com/iFrankStudio/OCEE/actions/runs/47285364482/job/144880637202) @49e0769：原生1/1 (18.64s)，8精确复演，B33i回归1/1 (17.88s)；[证据](./experiments/E001/evidence/B33j-write-boundary-native.txt)。真实变化延迟臂4/24项、错误对象v0真实写入1次零收入，重新读源2次(0,4)，正确create-only写Conflict，运行1314A、安装828A、终1073A；非Gas。其他三臂24项，未错误写。仅证明该提交路径失败，不是对象不可修改。
- B33k [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：普通CAS可修改v0对象，但旧买方仅对create-only v0结算。新增默认关闭的committed FIFO一次修正契约：仅成功普通CAS expected_version=0形成v1的当前未付任务，在原独立正确性/所有权/期限/余额/去重等门禁内结算；其他写权限及费用不变。脚本对照旧/新、错误修正、重复与过期；仅核验契约，不宣称自主恢复。待原生及旧契约/B33j回归，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33k 契约验收与 B33l 个体CAS恢复
- [B33k CI #47286671339](https://github.com/iFrankStudio/OCEE/actions/runs/47286671339/job/144884884872) @cf1984d：契约原生1/1 (0.27s)，旧承诺/跨期/B33j回归1/1 (0.01/0.38/21.78s)；[证据](./experiments/E001/evidence/B33k-table-repair-once-native.txt)。旧契约正确CAS仍0收入/15A费，新契约累计300A/35A费（含后续新任务），错误首次修正及v2不付、重复不付、过期不付；精确复演。仅脚本契约验收。
- B33l [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同B33j两源带×旧/新契约×绑定/预验证/同一CAS修复根12轨迹。真实错误写v0反馈确认后重读真实源、重算及核验摘要、普通CAS0→1，实际读当前offer确定是否推进，不假设缺省信用字段。观察者验证所有真实错误/修正、支付、状态及资源账本；新契约若完整应24项/5修正结算，旧契约正确修复字节仍4项/0修正结算。仅原固定环境，CAS策略预设，不是自主发明；待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B33l 验收、恢复链收束与 B34a 验证净价值反证
- [B33l CI #47287400763](https://github.com/iFrankStudio/OCEE/actions/runs/47287400763/job/144887297375) @5314533：原生1/1 (33.20s)，12精确复演，B33j回归1/1 (18.43s)；[证据](./experiments/E001/evidence/B33l-committed-cas-repair-native.txt)。真实变化同根旧契约4项/1正确CAS/0修正结算/终1023A；新契约24项/5错误写/5正确CAS/5修正结算/终1887A，运行6500A、安装1120A，全成本7620A，比预验证6961A多659A、绑定6279A多1341A。无新增grant或宿主纠错，预设规则。收束B33恢复链，不继续优化故意错误策略。
- B34a [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同B33h两源带及旧承诺买方，原直接/绑定/陈旧验证三臂与无承诺直接/绑定/陈旧三臂共12轨迹。无验证直接只实际读offer/source，绑定仍付费读当前公开版本，去除不用的验证/工具块及真实摘要计算。错误臂观察者在首错误写零收入端点停止，不假装VM处理缺省字段。独立买方不变，比较完整成本与风险，补足非承诺强基线；无控制器策略创造。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34a 验收与 B34b 真实信息规模的策略交叉
- [B34a CI #47288195692](https://github.com/iFrankStudio/OCEE/actions/runs/47288195692/job/144889922184) @068639a：原生1/1 (21.68s)，12精确复演，B33l回归1/1 (38.12s)；[证据](./experiments/E001/evidence/B34a-verification-value-native.txt)。同字节/变化两带，原承诺直接/绑定全成本6362/6279A，无承诺直接/绑定4535/4901A（安装307/479、运行4228/4422），均24项；无承诺直接比承诺绑定节1744A、比无承诺绑定节366A。陈旧同字节全24项，变化有承诺4项且无错误写，无承诺4项且真实错误写1次（观察者截停）。原B33的复用净价值不适用于更强无验证基线；可靠公开源无需购买承诺即可正确生产。
- B34b [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：24项、真实语义更新、2/6版本、16/64行源×无验证直接/无验证版本绑定/有验证绑定12轨迹；64行只在原16行之后追加48行未被请求数据，保持同周转条件内所有任务答案和价款一致。行数是研究者提供的控制器形状常量，真实读取/费用及资源账本和复演，不声称动态识别或策略学习。检验规模是否出现全成本优劣反转，保留截尾；待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34b 截尾验收与 B34c 全源复制消除
- [B34b CI #47294463199](https://github.com/iFrankStudio/OCEE/actions/runs/47294463199/job/144910500883) @2fde606：原生1/1 (10.47s)，12精确复演，B34a回归1/1 (12.58s)；[证据](./experiments/E001/evidence/B34b-source-scale-native.txt)。16行6/2版无验证直接均24项4535A，无验证绑定4901/4837A，有验证绑定6279/6215A。64行6/2版直接12/12项、无验证绑定12/13项、有验证绑定7/8项，全部Gas截尾，不能比较完整成本或宣称策略优势反转。固定300A后续收入不足以覆盖旧大源路径。
- B34c [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同B34b环境，mode10/11原无验证直接/绑定，与mode13/14原地查询直接/绑定四臂16轨迹。审计旧路径每项完整Slice+Concat，新路径以真实状态前缀后offset1直接FindByteStrided、只Slice29B并拼nonce；完整扫描、实际读取、买方、费用不变，移除不用direct块。不是新增原语、压缩或学习，先排除表示复制冗余，检验能否纯收入完成大源任务。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34c 完整经济交叉验收与 B34d 感知驱动选择
- [B34c CI #47310595340](https://github.com/iFrankStudio/OCEE/actions/runs/47310595340/job/144964637467) @836e70d：原生1/1 (18.38s)，16精确复演，B34b回归1/1 (15.89s)；[证据](./experiments/E001/evidence/B34c-copy-elimination-native.txt)。16行6/2版新直接全成本2773A，新绑定3132/3068A，均24项；64行旧两臂12/12或12/13截尾，新直接4501A、新绑定4428/4268A，均24项，净节73/233A。新直接安装273A、绑定438A；手写表示优化，非学习。真实全成本交叉成立。
- B34d [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同4环境×固定新直接/固定新绑定/同一按观察长度选择的根(mode15)12轨迹。已观察上次源长度小/空则直读，大则读当前版本并有条件复用；首次大源真实读后付费绑定版本（FIFO任务未结算不能前进），行数由实际reply计算。记录真实读源/读版本、成本与复演；仅固定环境，规则由研究者设定，验收后才研究跨环境变化/内生策略调整。不假定选择根成本优于最佳专用根。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34d 感知选择验收与 B34e 运行中规模转换
- [B34d CI #47313016882](https://github.com/iFrankStudio/OCEE/actions/runs/47313016882/job/144972887454) @8a94542：原生1/1 (13.43s)，12精确复演，B34c回归1/1 (14.37s)；[证据](./experiments/E001/evidence/B34d-observed-size-policy-native.txt)。mode15 四格同根d052866…，均24项，16行读24源/0版本，64行读6/2源及24版本。安装603A，运行2622/4179/3987A（16行/64行6版/64行2版），全成本3225/4782/4590A，高于各专用最优2773/4428/4268A，且均高于固定直接。行为选择成立，净经济价值未成立；非学习。
- B34e [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：同24项、2/6版，16↔64行随版本交替，两起始方向×两周转×固定直接/固定绑定/原mode15共12轨迹；固定两臂同样允许两种真实源长度并动态计算扫描行数；mode15严格原hash。逐槽核对真实源读及版本读；尤其大→小时额外版本读，小→大时冷绑定。完整费用和复演，保留截尾，比较同环境完整强对照；无新增环境接口或赠资，非内生学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34e 动态适应验收与 B34f 实测资源评价
- [B34e CI #47323492832](https://github.com/iFrankStudio/OCEE/actions/runs/47323492832/job/145008633115) @bdc7f52：原生1/1 (13.82s)，12精确复演，B34d回归1/1 (13.28s)；[证据](./experiments/E001/evidence/B34e-mixed-size-native.txt)。全部24项、无错误或Gas。6版两方向固定直接/绑定3761/3873A，感知4038/4059A；2版3761/3753A，感知3906/3927A。原同根真实转换，但未产生净经济优势；不继续优化手写规模阈值。
- B34f [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：独立有限同任务实测，冷缓存已真实读取且绑定后，在同一未结算任务上付费读三次自身资源余额、执行实际直接重读生产与版本匹配缓存生产，VM计算余额差并选择较低耗费候选，独立审计真实费用及选择、结算和复演。两规模×两tag同一根，不预设规模策略，冷缓存与试验开销全计。仅测边际路径及真实反馈选择，不称总策略最优、学习或跨任务保留。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34f 实测验收与 B34g 跨任务选择复用
- [B34f CI #47324546035](https://github.com/iFrankStudio/OCEE/actions/runs/47324546035/job/145012216451) @2e018d1：原生1/1 (1.79s)，4精确复演，B34e回归1/1 (21.21s)；[证据](./experiments/E001/evidence/B34f-measured-choice-native.txt)。16/64行两tag实测直接68/140A、已建缓存63/111A，均选择缓存，安装522A、运行247/395A、正额1000A。边际测量与实际账本一致，不等于完整经济优势。
- B34g [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：12项固定单源版本、两规模×测量一次后保留真实选择/无测量固定直读/无测量固定绑定三臂6轨迹。共享生产循环，固定根剔除试验和不可能路径；实际余额差选择跨后11项复用，按真实读槽/支付/到期/安装与运行成本及复演审计。固定绑定含冷绑定及首项再次版本验证；仅续体内经验、单版、预设比较器，不是持久学习或自主算法发明。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34g 跨任务经验验收与 B34h 冷成本及回本门槛
- [B34g CI #47325217868](https://github.com/iFrankStudio/OCEE/actions/runs/47325217868/job/145014512745) @dc0c3f3：原生1/1 (4.45s)，6精确复演，B34f回归1/1 (1.24s)；[证据](./experiments/E001/evidence/B34g-measured-transfer-native.txt)。两规模12项均付4300A；测量臂真实首项68/63、140/111A，后11项零源读、逐项版本确认。16/64行测量全成本2279/2999A、固定直读1608/2520A、固定绑定1655/2303A；经验跨任务行为成立但无完整净收益，边际选择忽略建立成本与安装成本。
- B34h [协议](./experiments/E001/DEV-S29-BOUNDED-LOCAL-WAIT.md)：原B34f单任务四轨迹同根，增加缓存建立前实际资源观测，四余额形成C/D/H三段真实费用，VM自行计算严格边际模型回本次数 floor(C/(D-H))+1（D<=H为无有限回本）。独立审计核对费用和最小整数边界，仍实际正确结算及精确复演。无未来任务数量、无价格调整或赠资；模型含测量开销、未计完整安装差，不是实际最优或经验驱动策略选择。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34h 原生验收与 B34i 实际全成本回本边界
- [B34h CI #47327471825](https://github.com/iFrankStudio/OCEE/actions/runs/47327471825/job/145022228280) @c96ca60：原生1/1 (2.25s)，四轨迹精确复演；B34g回归1/1 (6.52s)。[原始证据](./experiments/E001/evidence/B34h-cache-payback-native.txt)。16行 C/D/H=48/68/63A，严格回本10；64行76/140/111A，严格回本3；两tag一致，同根安装642A，运行274/422A，各付1000A。只是内生测量模型，不是策略总成本回本。
- B34i：不修改活动VM根、买方、任务、价格或预算，只在B34g同一真实12任务轨迹的每次有效付费写入后记录安装+累计实际运行A；两规模×原三臂（实测后沿用/直接/绑定），逐前缀按相同完成数比较；真实截尾仅比较共同前缀。记录首次固定缓存低于直接的前缀及实测策略低于两固定臂的前缀（没有则None），同时保留正常退出后的总成本。与B34h边际模型10/3对照，但不将其当作预测准确性门槛，二者成本口径不同。前缀非独立短任务世界，未含其反事实退出费用；完整12项另计退出。观察者使用历史门槛而非给VM未来数量；不宣称内生预测、持久学习或正式实验。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34i 验收与 B34j 生产中积累成本经验
- [B34i CI #47328126489](https://github.com/iFrankStudio/OCEE/actions/runs/47328126489/job/145024483992) @202b2bf，原生1/1 (5.54s)，6精确复演，B34h回归1/1 (1.87s)；[证据](./experiments/E001/evidence/B34i-payback-prefix-native.txt)。16行固定缓存12项仍比直接多47A；64行第4/5项缓存相对直接净节-15/+14A，12项+217A。两规模自主实测策略所有前缀均劣于最优固定臂，12项完整退出总成本2279/1608/1655及2999/2520/2303A（测量/直接/缓存）。边际回本10/3不等于全成本边界。
- B34j：保持B34g真实12任务、同单一源版本、资源和收入，两规模×旧测量/固定直读/固定缓存/生产中测量四臂。新根在第一项正常直读前后收费观察余额，保留这次实际读到的源和此前实际绑定版本，真实提交并取得信用；第二项先核对真实版本，缓存生产前后收费观察余额、计算两段费用并提交第二项，之后由实测比较决定余10项策略。不额外执行废弃竞争产物、不读两遍源来试验。四次观察仍收费；每个测量窗无信用/epoch变化、两窗间信用不混入差值；首两项不同tag但同源，不能称同任务反事实或一般因果比较。审计真实结算字节、源/版本槽、余额差、全成本与复演，比较原三臂；不预期必胜、不调价、不增加世界接口。仍是预设两次试探与比较器、续体记忆，不是持久学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34j 验收与 B34k 原生动作费用反馈
- [B34j CI #47329560629](https://github.com/iFrankStudio/OCEE/actions/runs/47329560629/job/145029391118) @c7e4fa9，原生1/1 (6.81s)，8精确复演，B34i回归1/1 (4.26s)；[证据](./experiments/E001/evidence/B34j-productive-observation-native.txt)。生产中测量16/64行72/63、148/111A，均选缓存，源读1、版本读12，均12付4300A。安装1029A、运行1326/1970A、全成本2355/2999A；比旧测量运行节46/122A但安装多122A，净差+76/0A，仍劣最优固定臂。
- B34k：固定B34j原12任务、同两规模与原四臂，增加第五臂，使用既有 JSON Read/Write 反馈 gas_charged+vm_gas_charged 而非四次资源余额查询。首项实际源Read及正常Write、次项实际版本Read及正常Write分别求两动作slice总费，VM在第二项真实支付后比较并决定余10项；源JSON payload须解码再生产，版本核对真实值。无新增ABI、原语、资源或付款，观察者独立核对四动作计费、真实产物与支付、精确复演及安装+运行全成本。两个计量窗包含各自前置局部指令和JSON解码/生产费用，不含后续反馈解析及各自窗口外工作，不是同任务反事实或全生命周期预测。保留负结果；待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34k 首轮静态验证失败与最小修复
- [CI #47335958465](https://github.com/iFrankStudio/OCEE/actions/runs/47335958465/job/145051260234) @0d44d86，编译成功、原生0/1 (4.93s)，16行旧四臂精确复演；新臂尚未执行，`InvalidProgram("register redefinition")`，B34j回归跳过。[失败原证据](./experiments/E001/evidence/B34k-receipt-observation-first-failure.txt)。
- 根因：`receipt_produce` / `receipt_hit` 的 lookup 定义局部21/22，拼接 emit 再定义同号寄存器。仅将 emit 局部20..23移至50..53并同步两个Write参数。原实验矩阵、反馈ABI、资源和评估规则均不变；不绕过验证、不修改失败历史。原路径重跑，仍待原生验收。G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34k 验收与 B34l 紧凑原生计费反馈契约
- [B34k CI #47336388508](https://github.com/iFrankStudio/OCEE/actions/runs/47336388508/job/145052722846) @e523a5b，原生1/1 (8.21s)，10轨迹精确复演，B34j回归1/1 (6.78s)；[原始证据](./experiments/E001/evidence/B34k-receipt-observation-native.txt)。16行JSON反馈臂真实两段594/121A，12付4300A，安装961A、运行1862A、全成本2823A；64行0付，运行2036A、安装961A、Gas截尾，仍有启动资源，单slice上限2000A而非账户枯竭。旧日志64行 measured=Some((41,0,1)) 是观察者将未完成窗口当零的报告错误，不是VM决定；本次只修正该截尾报告为None并打印部分费用。保留原始日志、不将截尾臂与完整臂比较净成本。
- B34l：新增显式 `WorldCall::ReadMetered`，映射同一普通Read，不改权限/计费/支付/调度；反馈为原稳定status字节、实际 world gas u64LE、实际 VM gas u64LE、仅Ok时原payload。原Read/ReadBinary及其哈希语义不变，新调用不额外开放隔离EXEC。坏UTF8无世界动作时仍报告实际已扣VM费用。先以正常活动VM测试同一读的成功/缺失/坏键、原二进制和JSON对照、真实资源守恒、准确费用、快照恢复与复演；尚非学习机制或净经济价值。大payload加17B头仍受既有VM值上限，未保证任意长度；后续需独立生产控制器测试。此为研究者新增通用表示接口，须版本化比较，不宣称在原ABI下自然涌现。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34l 契约验收与 B34m 紧凑反馈真实生产
- [B34l CI #47351865864](https://github.com/iFrankStudio/OCEE/actions/runs/47351865864/job/145106119008) @200edc1，program_bridge原生6/6 (0.04s)，六反馈轨迹精确复演；B34k矩阵回归1/1 (12.82s)，64行JSON截尾正确标为未完成。[证据](./experiments/E001/evidence/B34l-metered-read-feedback-native.txt)。同5B真实读取三ABI均world2/VM4A，反馈22/6/96B；缺失与坏UTF8准确反馈0/4及0/3A，无新增授权/支付。仅契约验收。
- B34m：保持B34k同两规模/12任务/原五臂，新增第六臂，仅把首两项生产样本的JSON Read替换为ReadMetered；真实status与两u64的高6字节检查，受限费用低16位解码并求和，保留原普通binary缓存形状；Write反馈、后续选择、实际结算、预算、收入不变。独立审计实际读+写费用与VM报告、产物及重放；完整安装+运行对比，JSON截尾不阻断其他五臂的匹配前缀。新增接口是研究者提供，费用窗口非整个任务/未来预测；不宣称持久学习或开放演化。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B34m 验收、B34收束与 B35a 经验跨根交接
- [B34m CI #47352837378](https://github.com/iFrankStudio/OCEE/actions/runs/47352837378/job/145109512257) @38c560b，原生1/1 (17.75s)，12轨迹精确复演，program_bridge 6/6 (0.04s)。[证据](./experiments/E001/evidence/B34m-metered-observation-native.txt)。紧凑反馈16/64行测量178/117、442/165A，均12项4300A，安装1111A、运行1442/2274A、全成本2553/3385A；16行比JSON少270A，64行恢复完成，但比生产中余额测量多198/386A、比最佳固定多945/1082A。接口工程价值成立、学习经济性不成立。结束B34固定环境成本优化，不增原语/调参寻找必胜；保留原所有负结果。
- B35a：转向跨活动程序的最小持久经验。原B34m相同12任务/单一源/两规模/价格/启动与到期；第一根只完成前两项真实计费生产，生成原始5B实测报告，保存臂通过普通付费Write将已绑定9B版本+报告写入普通自有键，无保存臂不写且同样正常返回。两臂都安装同一新消费根，前两项后由观察者以同一真实CAS切换active（非自主切换）；核验旧续体、反馈、return全部清除。消费根普通ReadBinary读取持久记录，检查状态/长度/选择位、实际公开版本匹配才冷读真实源并进入10项版本核对缓存生产；缺失/不匹配则直读，非保留整个数据缓存。两规模×保存/不保存，独立从真实费用重建报告、逐项支付、所有安装/保存/切换/恢复成本及精确复演。仅测试记录存在与后续实际路径的因果差异及代价，未测试变化版本或记录损坏；同版本、预设格式及消费规则、外部切换，非自主改写、长期记忆经济性或开放演化。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35a 首轮失败与入口顺序修复
- [CI #47353696906](https://github.com/iFrankStudio/OCEE/actions/runs/47353696906/job/145112498586) @6d1986b，编译成功，原生0/1 (0.72s)，首无保存臂最终paid=2而非12，B34m回归跳过。[失败证据](./experiments/E001/evidence/B35a-experience-handoff-first-failure.txt)。
- 代码审查确认消费根复用旧图时先retain done/failed和future块、再append entry，VM Continuation::start从main.blocks[0]进入而不是按名称寻找entry；第一块done恰有单Bytes参数，合法静态签名却直接返回空输入。只将实际entry移到首位，保持两个根的协议、任务、计费、CAS切换、报告内容及独立审计不变；尚未原生确认修复有效。未取得跨根经验结论，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35a 验收与 B35b 经验可访问性因果干预及过期隔离
- [B35a CI #47354083103](https://github.com/iFrankStudio/OCEE/actions/runs/47354083103/job/145113846557) @6f347b2，原生1/1 (3.72s)，4轨迹精确复演，B34m回归1/1 (9.24s)。[证据](./experiments/E001/evidence/B35a-experience-handoff-native.txt)。保存臂同一消费根4401b94…，14B（9B真实版本+5B报告）跨CAS切换有效，后10项由10源读变1源读；两规模均12付4300A。无保存/保存全成本16行2819/2865A（净-46），64行3891/3721A（净+170）；保存后的phase1节13/229A，安装+学习阶段多59A。64行正向配对净节不代表优于固定缓存2303A或无学习方案；到期的启动额度不同，最终earned余额保存臂仍低87/67A，不能等同生存余额改善。两臂writer不同，外部切换、单版本、固定格式和预设消费规则。
- B35b：两规模×稳定/真实版本周转×经验可访问/隔离，8轨迹。所有臂严格复用B35a保存根及同一消费根，不改活动图、任务价格、授资、安装、切换或原先经验写入；真实周转带从第3项开始version8且每行有效载荷XOR 0x5a，tag顺序与任务数不变，前两项仍version7，固定FIFO真实结算推进。消费前观察者仅在隔离臂重命名已付费保存的对象至未引用自有键，两个复演世界相同干预，保持字节、owner、version、存储占用、资源和买方余额，失效派生索引；非正常世界动作、非自主遗忘，作为受控反事实。独立核验同对照安装、学习、切换费相等，稳定可访问应真实选缓存、隔离应直读；版本变化且可访问应实际读版本拒绝旧经验后直读，隔离直接直读；逐项产物与新旧真实源、支付、读取路径、资源守恒、完整复演及全成本，报告稳定同根净节与过期防护成本。不证明持久学习可泛化或经验已能自主更新，后续需实际自主选择和多次更新。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35b 验收与 B35c 过期经验的实际重测与CAS更新
- [B35b CI #47355705611](https://github.com/iFrankStudio/OCEE/actions/runs/47355705611/job/145119512832) @2dca90b，原生1/1 (13.66s)，8轨迹精确复演，B35a回归1/1 (6.65s)。[证据](./experiments/E001/evidence/B35b-experience-causality-native.txt)。严格同根同安装/学习/切换费，稳定16/64行保留/隔离全成本2865/2878、3721/3950A，净13/229A；真周转2905/2878、3977/3950A，均损27A，实际拒绝旧版并正确生产。均12付4300A。保留臂最终earned仍低64/44或57/109A，非生存余额优势；因果干预是观察者隔离对象名而非自然遗忘。
- B35c：真实7→8版本在第3项结算前已改变（由第2项真实支付推进），源16→64及64→16且实际值变化，12任务/4300A/12000A启动/128到期/400tick不变。第一根前2项保存真实报告；外部CAS切换刷新根，实际读旧对象、真实读当前版本，识别不同才重测接下两项并以普通CAS expected_version=0替换14B记录，核验对象version=1。再外部CAS切换同一消费根（8项）；对照在第二切换前仅恢复真实旧14B内容、保持新对象版本/owner/空间/余额及费用，观察者干预非世界动作。两尺寸方向×新/旧记录共4轨迹。独立逐项账本、重测窗口实际费用/报告、普通CAS、旧版拒绝、新版利用与正确生产、跨根状态清除和精确复演；前两阶段同根同费用，测净经济与最终earned，不强求新经验优势。固定一次CAS版本0、预设测量/更新逻辑、两次外部切换，未实现任意次数或自主决定重测、真实演化，待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35c 验收与 B35d 真实重学成本回本对照
- [B35c CI #47356820327](https://github.com/iFrankStudio/OCEE/actions/runs/47356820327/job/145123451404) @1430734，原生1/1 (9.20s)，4轨迹精确复演，B35b回归1/1 (11.88s)。[证据](./experiments/E001/evidence/B35c-experience-refresh-native.txt)。16→64与64→16各自新/旧真实报告178/117与442/165A或反向，普通CAS更新后正确付完12项4300A；使用新/恢复旧记录全成本4789/4987及4349/4379A，净198/30A，earned净+123/+3A。两臂均已真实重学并付费，故仅新信息使用价值，不是重学本身回本。
- B35d：保持B35c相同真实两方向、12项任务、价格、启动/到期、两次外部CAS及第一根与最终8项消费根，新增真正不重学臂。中间两任务用同一旧经验消费图仅将循环限制为2，实际拒绝旧版、直读生产，不测费、不写新经验；最终消费根再次拒绝旧版。重学臂保持B35c真实刷新根。各臂只安装实际使用的三个根，安装差真实计入，无观察者内容替换或赠资。逐项正确产物、收入、资源守恒、两次切换与复演，核对不重学对象version=0且原字节不变，重学仍version=1且独立测量报告一致。完整退出费用及每次实际支付后的累计安装+运行费用比较，标记第5项后首个正净节前缀（非独立缩短任务的反事实，最后支付前缀不包含退出）。不预设胜出，不把同样预设的学习决策称为自主；未比较不学习固定缓存最优臂，未实现任意次数更新。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35d 编译失败、并行修复与重新触发
- [首轮 CI #47357497220](https://github.com/iFrankStudio/OCEE/actions/runs/47357497220/job/145125817511) @5a7d04b：E0277，比较数组元素含Vec<u64>不满足Copy，重复初始化[None;2]不能编译；新矩阵与B35c回归均未执行。[失败证据](./experiments/E001/evidence/B35d-refresh-payback-first-failure.txt)。
- 实际main已由并行推进提交ae8ac13552956d52934ae3aff0e761c37f05b794修复为[None,None]，核对差异只有此行。其提交未修改按路径触发的workflow，未产生新CI。保留该修复，本次只归档证据并更改workflow名称以触发最新main验收；不改变实验根、计费、统计或判定规则。尚无B35d结果，G0 GO/G1,G2 NO-GO。


### 2026-12-04 — B35d 验收与 B35e 策略经验跨版本转移
- [B35d CI #47359366324](https://github.com/iFrankStudio/OCEE/actions/runs/47359366324/job/145132412925) @f32944b，原生1/1 (9.55s)，4轨迹精确复演，B35c回归1/1 (10.35s)。[证据](./experiments/E001/evidence/B35d-refresh-payback-native.txt)。16→64及64→16重学/跳过全成本4789/4265及4349/3817A，净-524/-532A，earned净-9/-77A，全部12项4300A；无正净节前缀。更新记录有使用价值，不代表重学回本。
- B35e：固定B35d环境与外部两次切换、同一前2项真实保存根；原重学、跳过两臂外加跨版本保留策略与固定缓存两臂，两尺寸方向8轨迹。转移根读取旧真实报告、保留原记录及其源版本，不伪造新费用；若旧选择为缓存，实际读取当前版本（检查9B及Ok），冷读真实新源并只用新版本绑定，每项确认实际版本。旧报告仅作为策略先验，不使用旧数据；两阶段都不重测或更新。固定缓存臂从第3项起不读取经验，以原固定缓存生产图同样冷读并逐项绑定，真实安装费用全计。比较同产物/收入、源与版本真实读、资源守恒、最终earned、全成本与精确复演；固定缓存仍共享前两项学习成本，故仅检验后续经验转移是否优于无经验强策略，不代表完全无学习全局最优。两个旧报告都选缓存，不能证明策略跨版本普适、转移由个体自主发现或可应对中途继续周转。保留负结果，不增权限、原语、价格或授资。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-04 — B35e 原生验收（负向经济边界）
- [原生 CI #47365271932](https://github.com/iFrankStudio/OCEE/actions/runs/47365271932/job/145153267722) @bb4b989e82374942f0c0f70ae2dacf5027602796：B35e 1/1 (19.64s)，B35d回归1/1 (10.54s)，8条轨迹均12项结算、精确复演。16→64及64→16重学/跳过/转移/固定缓存全成本分别4789/4265/4103/3713A及4349/3817/3847/3457A。转移相对固定缓存均多390A，最终earned少144/92A；相对跳过净节162/-30A，earned差+11/-57A。旧报告保留不等于旧数据有效；两报告均选缓存，固定缓存仍承担共同前两项学习费用，不能视为无学习最强基线。未证明自主适应净收益。G0 GO/G1,G2 NO-GO，未进入正式E001。
- 下一证据缺口：在不改变价格、预算、正确性要求下，先以无学习固定直读与固定缓存对照验证真实版本周转导致的策略收益反转；未实施，不预设正结果。


### 2026-12-05 — B35f 无学习真实周转对照（实施冻结）
- 按上一检查点00ac606预注册的64行/12项/单版或6版每版2项、4300A买方、12000A启动、128到期、96开始、400tick界、8A旧承诺契约实施。固定直读复用B34g mode1；固定缓存复用mode2生产图，去掉额外冷启动版本读，逐项真实版本ReadBinary状态/长度检查，失配才真实读源并绑定本次观察版本，后续生产与买方结算不变。两臂只安装各自实际根、无学习/经验写入/外部切换/额外生产器/资源或权限改变。同一根各自跨两环境，逐笔费用/资源守恒、真实读槽、正确产物、匹配结算和精确复演。只以完整配对全成本差严格异号判收益反转；同时报告earned差和到期，不要求反转成功；任何截尾保留、不作低成本优势。版本边界在真实FIFO结算后推进，不适用任意异步更新；两种带按预注册改变源内容而非只改标签。不是学习证据。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35f 验收与 B35g 首次实际周转触发策略退出
- [B35f CI #47471939484](https://github.com/iFrankStudio/OCEE/actions/runs/47471939484/job/145522331291) @03845ca，原生1/1 (4.00s)，4轨迹精确复演，B35e回归1/1 (16.89s)。[证据](./experiments/E001/evidence/B35f-no-learning-turnover-native.txt)。64行单版/6版时固定直读均2520A，固定缓存2435/2625A，净85/-105A严格异号；均12项4300A。缓存源读1/6、版本读12，直读12源/0版本；earned差-7/-228A。成本反转成立，生存余额反转未成立。
- B35g：以B35f两根保持原内容hash，对同64行12项与原预算/收入，新增同一退出根；单版、6版及中间3版（每版4项）各三臂9轨迹。退出根初始沿用固定绑定策略，真实读到与非空旧绑定不同的版本时，不进行额外探测，清空旧缓存及绑定，永久转入直读；初始空绑定不当作周转。后续不读版本，无法再发现恢复稳定；无未来版本表、无额外授资、无外部切换、无新增原语，费用全计。审计缓存期和退出槽、真实正确产物/结算、完整资源守恒与复演，报告相对两固定臂以及各自最强全成本和earned的差值；不要求胜出，不改变规则追求优势。这是研究者规定的单向低成本反馈规则，不是学得阈值、持久学习或自主程序演化；中间周转用于检验过早退出的局限。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35g 原生验收与 B35h 离线费用模型（负结果收束）
- [B35g CI #47472466419](https://github.com/iFrankStudio/OCEE/actions/runs/47472466419/job/145524057210) @7b0ba176：原生1/1 (5.76s)，9条轨迹精确复演；B35f回归1/1 (2.39s)。[原生证据](./experiments/E001/evidence/B35g-turnover-abandon-native.txt)。单版/3版/6版固定直读2520/2520/2520A，固定缓存2435/2511/2625A，首次真实周转永久退出2530/2719/2761A，均12付4300A。退出槽分别无/4/2（0起），全成本劣于每环境最优95/208/241A；最终earned 3981/3916/3916A，固定直读3992A。真实反馈改变行为成立，经济优势不成立。
- B35h 离线账本诊断（非新增原生实验）：从上述实际支付前缀分解，直读安装340、首项171、后续每项181、退出18；固定缓存安装469、首项188、命中160、失配198、退出18；永久退出安装535、首项195、命中162、首次失配204、退出后直读183、终止18A。12项、v版本、首次周转槽k（1..11）时，模型 D=2520，C=2435+38(v-1)，A=2530（无周转）或2803-21k。使用归档原生日志实际核对9个唯一模式/环境全成本完全一致；枚举11个任务间隙中至多5次周转的1024种二进制带，模型退出根0次胜直读、0次胜缓存，较最优多82..309A，较直读多10..262A，较缓存多31..309A。仅为由已测固定费用推导的条件外推，未原生运行1024带，不能外推到异步周转/不同任务/长度/时序与earned余额。证据不支持继续调永久退出阈值。
- 下一研究转向独立生命周期长度与策略安装成本摊销：固定64行、每次真实语义更新、买方既有契约与原价格/启动额度/到期，先核对原生买方任务数限制与400tick截尾；若合法，预冻结24项或更长任务、相同前缀与首个周转槽的稳定后缀，固定直读/固定缓存/原退出根三臂（循环上限变化须计入安装成本并声明新hash），分别审计全成本、earned及截尾。增加任务只增加实际履约可得收入，不赠资，不把跨长度差当纯策略效应。先检验离线模型是否跨长度失效，勿新增学习接口或调整资源求胜；尚未实施/原生验收。G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35i 生命周期摊销原生协议（冻结）
- 既有 table_escrow 构造器允许1..24任务、1..6源、8192A总额，既有期限512tick；沿用B35g 400tick截尾、96启动、128额度到期、12000A启动且无后续grant、首1000A后300A、8A承诺契约。12项已验收参照；24项7900A买方全部预承诺，仅按正确履约给付。固定64行、前三张带严格保留原12项的tag与语义版本周转（单版、槽2/4/6/8/10、槽4/8）；额外12项重复原tag顺序但nonce唯一，保持第12项时实际版本，不增加周转或未来信息。三臂只改变各自future_header循环上限至24，重新计算真实安装费及hash，不加策略/原语/额度。
- 预先按B35h分解预测24项直接4692A、缓存4355/4545/4431A（单/6/3版）；退出根4474/4957/4915A，忽略可能的循环上限编码差与时序变化。比较实测是否符合，完整匹配轨迹才判净成本；分别报告earned、到期、实际读槽、正确产物、真实支付及精确复演。若截尾则保留，不延长400tick救结果。24项更高收入与长稳定后缀同时变化，不能称独立纯长度效应；不要求退出根胜出，不称策略学习。待实施/原生验收，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35i 验收与 B35j 受控周转位置反事实
- [原生 CI #47474485962](https://github.com/iFrankStudio/OCEE/actions/runs/47474485962/job/145530594171) @9d7a492：B35i 1/1 (11.08s)，9轨迹精确复演，B35g回归1/1 (6.70s)。[证据](./experiments/E001/evidence/B35i-turnover-lifetime-native.txt)。24项单/6/3版全成本D=4692A，C=4355/4545/4431A，A=4474/4957/4915A，全部与冻结预测相同，安装340/469/535A不变、hash改变。均24付7900A，169..175tick结束，无Gas截尾。缓存相对直读节337/147/261A、earned多245/24/103A；动态退出相对缓存多119/412/484A，earned少28/124/203A。固定缓存在三张稳定后缀带中同时取得全成本与earned优势；非学习或开放演化。
- B35j：不再改变长度、价格、根或版本数。固定24项、6个真实语义版本、相同tag/nonce/单价与原B35i 24项根hash，将五个周转位置从早段[2,4,6,8,10]移至后段[14,16,18,20,22]；原早段配对保留，追加均匀周转[4,8,12,16,20]作为中间对照。三臂九轨迹，保持原始语义版本7..12内容和计费，不透露未来。根据已冻结模型，D=4692、C=4545均不随周转位置变；首次周转槽2/14/4时退出根4957/4705/4915A。分别审计全成本、真实earned与到期，尤其测试相同全成本是否仍存在由启动额度到期引发的最终余额差，不能用全成本替代实际生存余额。仅时序干预，任务内容随版本真实更新而变化；不预设余额符号。待实施/原生验收，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35j 验收与 B35k 启动相位因果对照
- [B35j CI #47474768936](https://github.com/iFrankStudio/OCEE/actions/runs/47474768936/job/145531492285) @330ed66：原生1/1 (13.34s)，9精确复演，B35i回归1/1 (11.36s)。[证据](./experiments/E001/evidence/B35j-turnover-timing-native.txt)。早/晚/均匀周转均24付7900A，三根hash与B35i一致；直读4692A、缓存4545A、退出4957/4705/4915A，预测9/9匹配。直读earned5420A，缓存5444/5475/5409A、到期9911/9880/9946A；缓存全成本相同而earned跨带差66A，均匀带虽省147A却少11A最终余额。完整轨迹的守恒式 earned=12000+7900−全成本−到期额度，额度已归零；并非测量误差，成本排序不能代替生存余额排序。退出臂仍无最优优势。
- B35k：固定B35j三带、24任务、6源及两个强固定根（原hash不变），只改变首次自主tick从96提前至64或推迟至112，共12新轨迹，原96为已验收参照。保持实际安装时点、12000A初始额度、128到期、7900A有限买方、价格、400tick截尾与无后续grant不变；等待使用原tick(None)，不注入外部资源或额外任务，不改世界/VM或根。独立记录到期前累计费用、到期时已付任务数、到期额度、最终余额及全部实际读/支付/复演。检验相同全成本与产物下，启动相位改变earned排序；不预设反转、保留截尾。若全部任务在到期前结束，按实际剩余启动额度单独报告，不混同earned。仅是研究者控制启动时点的机制诊断，不是个体自主选择或学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B35k 验收与 B36a 资源观察可辨识性
- [B35k CI #47476123926](https://github.com/iFrankStudio/OCEE/actions/runs/47476123926/job/145535892762) @721b3cf：原生1/1 (15.89s)，12新轨迹精确复演，B35j回归1/1 (12.73s)。[证据](./experiments/E001/evidence/B35k-turnover-start-phase-native.txt)。全部24付7900A、原根hash与全成本不变(D4692/C4545A)。早/晚/均匀环境缓存相对直读最终earned差，启动64为−257/−196/−277A，96为+24/+55/−11A，112为+105/+186/+114A；到期前已付任务数分别直读21/10/5、缓存19或20/9或10/4或5，守恒逐tick通过。启动相位因果反转成立，非自主启动。结束B35固定策略时序扫查。
- B36a：检查真实资源传感器 /sys/resource-status 目前仅返回used/capacity/a_available，不能直接分辨短期额度与持久收入。构造两合法携带式table买方世界：初始额度120/20A、同一真实源与同一nonce/tag/版本正确收据、预承诺价格100/200A（各自总额恰为价格），相同step实际普通create-only写入付费5A并获得真实支付。随后同一付费资源Read成本2A，预期两臂同为213A及相同storage，实际快照分叉重放；此时组成113+100/13+200A。空tick越过128到期，无额外收入/赠资，第二次同一资源Read预期98/198A。审计真实支付、相同第一观测完整字节、账本与精确复演。仅证明该单次传感器的观察混叠，不声称全历史或其他可见信息不可辨识；初始配额和买方价不同是明确研究者构造，非策略收益对照。宿主驱动契约诊断，不新增世界接口、不改原规则。待实施/原生验收，G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B36a 首轮编译失败与最小修复
- [CI #47477602088](https://github.com/iFrankStudio/OCEE/actions/runs/47477602088/job/145540675500) @90ebd1a：E0425，两处read辅助函数不在测试作用域，两个原生测试均未运行。[失败证据](./experiments/E001/evidence/B36a-resource-observation-alias-first-failure.txt)。修复33e3ace仅改为显式普通Action::Read，未更改冻结条件、计费或断言；cf296b2重新触发CI。尚无B36a原生结论，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36a 验收与 B36b 已有反馈推断
- [B36a CI #47477686931](https://github.com/iFrankStudio/OCEE/actions/runs/47477686931/job/145540933828) @cf296b2，原生1/1 (0.13s)，两轨迹精确复演，旧carrying契约1/1 (0.28s)。[证据](./experiments/E001/evidence/B36a-resource-observation-alias-native.txt)。两臂第一次完整JSON均为a_available213/capacity262144/used45，分别含113+100、13+200A；到期后付费读98/198A。单次传感器混叠成立，不代表完整历史混叠。
- B36b：先不新增资源传感器。复用已验收固定直读生产图，唯一新尾部在真实正确任务支付后消费已有Write JSON中的a_credited，再用普通付费ReadBinary读取resource-status；以a_available−真实credit计算当前短期额度，返回持久收入/短期额度各u16LE（仅本夹具数值范围）。同一冻结活动根、单一64行真实源与真实单任务，初始额度12000/11900A、预承诺支付1000/1100A，均在128前完成；相同长度价格避免反馈表示成本差。实际费用必须全由尚未耗尽的启动额度承担，观察者独立核验真实支付、完整相同传感器字节、VM报告对应读取时刻的真实组成、尾部费用、空tick越过128后实际余额与付费读、账本及复演。无额外赠资、无宿主传入正确答案或未来信息，不改世界规则；同一根在受控单笔、已知前期条件下推断，不代表任意历史/重启/到期识别，非策略学习。若费用或观察不等则保留失败，不调整预算追求一致。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36b 验收与 B36c 历史缺失反事实
- [B36b CI #47484424737](https://github.com/iFrankStudio/OCEE/actions/runs/47484424737/job/145562643699) @55cff2b：原生1/1 (1.23s)，两轨迹精确复演，B36a回归1/1 (0.16s)。[证据](./experiments/E001/evidence/B36b-resource-credit-inference-native.txt)。同根bfff7e6…真实支付1000/1100A，完整资源观测同12408A/capacity262144/used6388；VM正确返回1000+11408/1100+11308A，读取前费用均592A，尾26A，实际到期11382/11282A，后续付费读998/1098A。已知单笔、启动额度充足时，现有反馈足以推断；不需要新世界接口。
- B36c：严格复用B36b根hash与64行单版本源、当前任务nonce/tag/价格1000A；在启动VM前由宿主普通正确create-only写入另一独立nonce/tag的真实首任务，支付100/200A。两臂启动12000/11900A、买方总1100/1200A；当前任务相同且实际VM反馈同，安装/生产/读取费用与完整资源观测在两臂应相等，初次支付未传入VM输入，显式研究者构造的历史丢失而非自主重启。全程启动额度充足、128前完成；独立真实支付/费用/资源组成、同一根报告与实际组成差、到期后真实余额、精确复演。预期单笔推断将先前持久收入误归为短期额度（100/200A），不修正算法求胜。不是全历史不可辨识，也不是同初始资源经济性比较；若观测不同或根报告不同保留失败。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36c 验收与 B36d 跨根资源历史
- [B36c CI #47485059712](https://github.com/iFrankStudio/OCEE/actions/runs/47485059712/job/145564677356) @97b2be6：原生1/1 (0.80s)，两轨迹精确复演，B36b回归1/1 (0.81s)。[证据](./experiments/E001/evidence/B36c-resource-missing-history-native.txt)。同根、当前真实1000A支付、总观测12503A、相同报告1000+11503A，实际1100+11403/1200+11303A，误差100/200A；最终付费观测1098/1198A。历史不完整时原推断失效。
- B36d：沿用两种启动12000/11900A、首任务100/200A、次任务1000A及64行源。第一活动根从真实首任务Write反馈提取credit，以普通付费create-only写入1B自有记录（夹具范围100/200，显式限制，不通用账本），然后正常退出；两根实际安装费用全计，观察者真实CAS切换至同一消费根，清除旧续体/反馈/return。消费根先真实完成第二任务，再普通ReadBinary读取记录，严格长度与状态核验，累加两次实际收入并读取原resource-status推断组成；缺失记录返回空Bytes（不声称余额已知），不影响已完成的正确生产。每环境保留/隔离两臂，观察者仅把已付费对象改名至同长度未引用键，保持字节/owner/version/存储/资源，两个复演世界同干预；非自然遗忘。全部128前且额度充足，逐笔支付、记录字节、切换、读取、报告与真实组成、完整费用/到期/复演；不得把未知当0或声称经济优势。固定记录与规则、外部切换、未覆盖任意次数或跨到期，非自主学习。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36d 验收与 B36e 到期跨越反例
- [B36d CI #47486114623](https://github.com/iFrankStudio/OCEE/actions/runs/47486114623/job/145568034568) @6c1f23c，原生1/1 (4.51s)，四轨迹精确复演，B36c回归1/1 (1.35s)。[证据](./experiments/E001/evidence/B36d-resource-history-handoff-native.txt)。两环境均真实2次结算1100/1200A，同writer71fb78c与consumer77f5bb0；保留记录准确返回1100+10713/1200+10613A，隔离返回空。保留/隔离总费用1313/1273A、安装859、切换6A；均在到期前付费，最终earned相同1100/1200A。信息恢复成立、经济优势未验证，观察者切换及改名非自主。
- B36e：保持B36d两个根hash、两环境、任务、价格、初始额度及安装/切换完全不变。只运行保留臂，在第二任务真实结算且普通ReadBinary真实读出1B历史后、下一次自主tick之前，由宿主用原tick(None)暂停至step129（已实际跨过128到期）。核对旧续体/反馈不变、无空tick费用或新增资源；继续原VM，读取原resource-status，独立账本计算到期后实际earned及费用。原报告算法将两笔毛收入视为持久余额，扣除到期后VM/Read成本会使a_available<credit；现有U32 Sub回绕且PackU16Le检查范围，预期返回InvalidCode而非有效报告。按实际结果保留反例、故障费用及最终余额，绝不调整根求胜；两新轨迹+原B36d回归。暂停是宿主时序干预，非个体等待策略；不新增世界接口。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36e 验收与 B36f 相位条件推断
- [B36e CI #47487586502](https://github.com/iFrankStudio/OCEE/actions/runs/47487586502/job/145572698635) @1d29233，原生1/1 (1.98s)，两轨迹精确复演，B36d回归1/1 (3.93s)。[证据](./experiments/E001/evidence/B36e-resource-history-expiry-native.txt)。同两根与两笔支付1100/1200A；读取后跨128，真实读时余额1082/1182A、quota=0，原尾部InvalidCode实际扣22A，无报告；最终1060/1160A，总费用1309A、到期10731/10631A。真实收入历史不等于现存储备。
- B36f：不增接口，既有普通Observe付费1A返回同一时刻(step,余额,容量,endpoint)。保留B36d writer及消费根生产/历史读取逻辑，仅替换报告尾部为Observe JSON解析与相位分支：显式内置当前世界契约的128到期且不补充；step<128且已知启动额度充足时仍按累计收入推断，step>=128则持久余额=真实余额、短期=0。报告4B u16LE对应Observe观测时刻而非返回时刻；前期若余额小于毛收入则返回未知而非回绕。原两环境、保留/隔离臂×是否沿B36e同点暂停（8轨迹），隔离仍未知且不读取Observe；暂停仅在保留臂有必要，隔离臂也在真实缺失反馈后等到129作为控制。完整真实账本、费用、根hash、准确性/未知、复演，比较与原B36d/e。固定128及已知启动充足是研究者给定契约，不是个体学得规律，不适用于任意配置、提前耗尽、补充额度或跨任意历史，不证明经济优势。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36f 验收与 B36g 无相位资源分解
- [B36f CI #47493502686](https://github.com/iFrankStudio/OCEE/actions/runs/47493502686/job/145591318429) @5aac77b，原生1/1 (5.77s)，8轨迹精确复演，B36e回归1/1 (1.39s)。[证据](./experiments/E001/evidence/B36f-resource-history-phase-native.txt)。保留臂正常/跨期全成本1426/1422A，安装930A；正常报告1100+10646/1200+10546A，跨期报告1086+0/1186+0A且正常返回，最终1018/1118A，较原故障臂少42A余额。隔离仍未知，跨期最终1094/1194A。正确推断不等于经济优势。
- B36g 机制推导：仅对有限携带契约，设完整累计毛收入C、当前总余额B=Q+E（Q为临时、E为持久），初始E=0，Q优先消耗、只减不增，收入仅入E。当Q>0，历史始终未耗尽Q，因此E=C；当Q=0，E=B<=C。于是 E=min(B,C)，Q=max(B−C,0)。这一分解不需要任何到期时点、时钟或预设128，且理论覆盖提前耗尽（尚未原生验证）。若缺历史、重新补充Q、外部持久授资或混合资源支出则不保证成立。
- 原B36d writer及消费生产/历史逻辑不变，另建余额分解尾部：普通原resource-status读取，解析真实总额，以U32比较在夹具小范围内决定分支，B>=C返回C与差值，否则返回B与0，不把负差回绕打包；缺记录仍未知。原两环境×保留/隔离×正常/跨128受控暂停共8新轨迹，完全沿用B36f干预及任务；比较真实报告/完整成本与原B36d/f，核对根不含期限常量或Observe调用、独立账本与精确复演。仅为研究者推导的契约不变量，不是个体发现或学习。待实施/原生验收，G0 GO/G1,G2 NO-GO。
- B36g 实施303508a后静态复核发现原报告截断7条而非6条，保留旧减法导致断言失败风险；4edc5b6改为按已解析余额寄存器15定位截断，不改变预注册机制。9a9a36c重新触发修复版CI，原首次CI如失败仍需归档。尚未原生验收。


### 2026-12-05 — B36g 验收与 B36h 提前耗尽
- [B36g 首轮 CI #47496796512](https://github.com/iFrankStudio/OCEE/actions/runs/47496796512/job/145601641642) @c4defba：构造根断言16!=15，未执行轨迹，已归档[失败](./experiments/E001/evidence/B36g-resource-history-balance-first-failure.txt)。此前4edc5b6最小修复后的[CI #47496875347](https://github.com/iFrankStudio/OCEE/actions/runs/47496875347/job/145601871407) @9a9a36c，原生1/1 (7.91s)，8轨迹精确复演，B36f回归1/1 (8.31s)。[证据](./experiments/E001/evidence/B36g-resource-history-balance-native.txt)。保留臂全成本正常/跨期均1340A、安装881A，较相位臂省86/82A；正常报告1100+10691/1200+10591A，跨期1082+0/1182+0A，最终1051/1151A，比相位臂多33A但比原故障臂少9A。隔离仍未知、跨期最终1094/1194A。无相位分解成立，未证实经济收益。
- B36h：保持B36g两个已验收根hash、64行源、首任务100/200A、次任务1000A、128到期与外部真实CAS切换、保留/隔离对照；仅初始额度从12000/11900降至1280/1250A，无跨期暂停。选择额度依据旧真实安装881、读取前1309与全成本1340A，预期能完成两笔支付且读取前额度耗尽；不提供补充、不救截尾。独立账本按每步累计费用计算Q=max(startup-fees,0)，E=总余额-Q，在真实step<128且Q=0、E<C时验证同根资源报告；隔离仍未知。记录首次真实耗尽step、支付进度、全部费用与到期（预计0）及精确复演。保留Gas/错误/截尾为负结果，不将预测当实测，不因费用改变而调整额度。四新轨迹及B36g回归；只验证契约不变量，未验证自主发现或经济优势。待原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B36h 验收与 B37a 资源条件履约决策
- [B36h CI #47510785863](https://github.com/iFrankStudio/OCEE/actions/runs/47510785863/job/145645328216) @3757ab6，原生1/1 (4.05s)，四轨迹精确复演，B36g回归1/1 (8.17s)。[证据](./experiments/E001/evidence/B36h-resource-history-early-exhaustion-native.txt)。1280/1250A启动，额度在step13/12耗尽；全部两笔1100/1200A真实支付、到期0A。保留臂准确报告1071+0/1141+0A，最终1040/1110A；隔离返回未知，最终1085/1155A。保留多45A费用且少45A持久余额。无相位分解在提前耗尽成立，但仅报告信息尚无经济性，收束B36。
- B37a：进入信息驱动的实际履约决策。有限携带契约同64行源、128到期、首200A次1000A，新增真实第三任务100A（预承诺总1300A，唯一nonce/tag）。两环境启动12000/1450A，均不暂停；原B36d writer真实保存首笔收入、同外部CAS交接。三臂：资源分解消费根在第二次支付后读取历史与真实总额，只有推断临时余额>=256A才继续第三笔直读生产；不足或缺史退出；固定继续、固定停止根在第二支付后直接继续/退出，不读取历史或资源。256为依据此前真实直读约181A而预设的保守测试阈值，第三笔100A价格与成本量级是研究者先验，不是观察所得预测；当前任务价格不由旧offer提供。固定臂也共用writer及其已付记忆成本，非全局最优。各根安装、切换与全部真实费用计入，独立审计任务产物、实际支付/未付买方余额、决策观察时真实Q/E、最终到期后earned、复演。预期富额度继续可增加earned、低额度继续可能损耗earned；不要求适应臂胜出，若截尾/阈值不足如实保留。该两环境总余额也可能区分，不证明资源组成相对总余额的独特价值；后续需匹配总额反事实。仅受限世界内履约，固定阈值、非自主学习。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37a 原生验收与 B37b 固定策略经济交叉点（冻结）
- [B37a CI #47511232094](https://github.com/iFrankStudio/OCEE/actions/runs/47511232094/job/145646722994) @9945821：原生1/1 (3.99s)，6轨迹精确复演；B36h回归1/1 (2.76s)。[原生证据](./experiments/E001/evidence/B37a-resource-fulfillment-native.txt)。启动12000A时适应/继续/停止分别完成3/3/2项，费用1588/1360/1152A，最终earned1300/1300/1200A；启动1450A时2/3/2项、1400/1360/1152A、1200/1300/1200A。适应根两次观测Q=10634/84A，均E=1200A。低额度固定继续仍可用完剩余临时额度且多赚100A，适应停止未获经济优势；适应安装935 vs 固定763/743A，观察本身改变预算。不得调阈值挽救原负结果。
- B37b：严格复用B37a三根、同writer、源/任务/价格/契约、到期与启动方式；仅改变启动额度为1200/1260/1320A，9新轨迹。冻结条件模型：若完成且费用与B37a固定臂相同，继续最终E=1300−max(1360−S,0)，停止E=1200−max(1152−S,0)，故固定继续减停止预测−60/0/+60A；适应根在三带均应停止，若费用保持1400A则E=1000/1060/1120A。该模型不保证执行中资源足够或计费不变；如Gas/截尾/费用差/观测不一致，保留实际失败、不补资、不调整阈值。独立核对真实支付/未付买方余额、观测时资源组成、完整费用、根hash及精确复演。检验全成本交叉点与持久余额交叉点不同，及观察成本是否使适应根劣于两个固定臂；不同起始额度是明确研究者控制，不是总余额匹配、学习或演化证据。待实施/原生，G0 GO/G1,G2 NO-GO。

- B37b 实现 `dbc8d94` 仅将原测试矩阵参数化、添加三个启动额度；不改个体根或世界规则。`1b366d4` 触发[定向 CI #47512579395](https://github.com/iFrankStudio/OCEE/actions/runs/47512579395)，B37a原矩阵作为回归，B37b待原生结果。不得将预测值记为已测值。


### 2026-12-05 — B37b 验收与 B37c 匹配总余额反事实（冻结）
- [B37b CI #47512579395](https://github.com/iFrankStudio/OCEE/actions/runs/47512579395/job/145650980388) @1b366d4：原生1/1 (5.99s)，9新轨迹精确复演，B37a回归1/1 (3.85s)。[原生证据](./experiments/E001/evidence/B37b-resource-fulfillment-crossover-native.txt)。三额度1200/1260/1320A，适应/继续/停止全成本恒1400/1360/1152A，分别完成2/3/2项，无截尾、三根hash不变。最终earned适应1000/1060/1120A、继续1140/1200/1260A、停止1200/1200/1200A。预测9/9一致，固定策略净收益−60/0/+60A，适应根被两个固定臂严格支配。三次真实观测Q=0、E=1034/1094/1154A，未改变阈值。原工作流恢复手动，非全仓回归、非学习证据。
- B37c：在不改根、不增加传感器的前提下，检验资源组成是否提供总额之外的决策信息。复用B37a三根与writer、64行源、三任务相同nonce/tag/版本、首200A/末100A；高临时额度环境启动1700A、第二价格1000A、买方1300A；低临时额度环境启动1200A、第二价格1500A、买方1800A。第二价格均四位，预测适应根读取前全费用1366A不变，两臂同总量1534A，组成Q/E分别334/1200、0/1534，固定阈值选择继续/停止。冻结预测（适应/继续/停止）高环境最终1300/1300/1200A、低环境1500/1640/1700A；前提是原费用及成功履约不变。逐步校验真实费用、完整资源JSON、两笔实际反馈、第三正确产物及支付、未付余额、到期和精确复演；若总量或完整字节不等则保留实际结果，不调额度求匹配。仅单次资源观测匹配，不宣称完整历史不可区分；第二价格变化是历史信息，不能解释为相同初始经济性。主要命题是组成能否导致相同总量下的不同实际行为，净收益另报、不预设适应优势。固定阈值及环境由研究者给定，尚无自主学习；待实现/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37c 验收与 B37d 等信息成本决策消融（冻结）
- [B37c CI #47512865173](https://github.com/iFrankStudio/OCEE/actions/runs/47512865173/job/145651874537) @2f5d279：原生1/1 (6.07s)，6轨迹精确复演，B37b回归1/1 (9.03s)。[证据](./experiments/E001/evidence/B37c-resource-fulfillment-matched-total-native.txt)。同一适应根真实step15、完整JSON均{"a_available":1534,"capacity":262144,"used":14928}，读取前费用1366A，Q/E为334/1200、0/1534；分别真实履约第三项/停止。高环境适应/继续/停止最终1300/1300/1200A，低环境1500/1640/1700A，全部冻结预测匹配。单次观察混叠与历史条件决策成立，整体经济优势不成立，不能声称完整历史相同。工作流恢复手动。
- B37d：严格沿用B37c两个世界与原writer/适应根（不变hash），另两个决策消融根仅将balance_pack最后EqU32(13,14)替为EqU32(13,13)（强制继续）或EqU32(10,12)（256与0x80000000必不等，强制停止），其余指令、全部有偿读取、历史推断、分支与生产逻辑不变。三个根规范字节长度须一致，分别核对实际安装/读取前费用、完整观测及每环境真实资源组成；根hash预计不同。三臂六轨迹，冻结预测：高环境适应/强续/强停1300/1300/1200A，低环境1500/1412/1500A；继续/停止全成本1588/1400A，净收益差+100/-88A。若实际成本不匹配、缺史、截尾或分支异常则保留，不修改规则求胜。仅检验已支付信息成本后的边际决策价值，并报告与B37c无观测固定臂的整体负结果；不将人为等权世界平均或成本匹配消融冒充真实总体优势，不证明自主学习。待实现/原生，G0 GO/G1,G2 NO-GO。

- B37d 实现 `1bbc11b`，原适应根未变，新增等字节长度分支消融根及测试矩阵，`88d109f` 触发[定向CI #47513068225](https://github.com/iFrankStudio/OCEE/actions/runs/47513068225)，B37c回归与B37d待原生验收。


### 2026-12-05 — B37d 验收与 B37e 结构性成本诊断
- [B37d CI #47513068225](https://github.com/iFrankStudio/OCEE/actions/runs/47513068225/job/145652510535) @88d109f：原生1/1 (7.58s)，6轨迹精确复演，B37c回归1/1 (6.66s)。[证据](./experiments/E001/evidence/B37d-resource-fulfillment-equal-information-native.txt)。三根规范字节长度相同、真实安装935A、切换6A、第二支付前缀1325A、读取前1366A，step15完整JSON均相同；适应/强续/强停高环境最终1300/1300/1200A，低环境1500/1412/1500A。继续/停止全成本1588/1400A，边际净收益+100/-88A，6/6预测匹配。仅改变实际分支比较的两个操作数，在已支付相同信息费用后，资源组成条件决策有正的边际价值。相对于B37c不读取信息的固定臂，整体经济优势仍不成立。两个世界人为等权时适应总2800A，等费强续2712A、强停2700A；低成本固定续2940A、固定停2900A。不可解释成一般总体收益、个体自学或开放式演化。原工作流恢复手动。
- B37e 离线成本诊断（非新增原生轨迹）：高环境适应继续已经获得全部1300A，低环境适应停止的真实总费用1400A，最终E=1700−max(1400−1200,0)=1500A。若原环境、支付与决策保持且仅降低低环境完整费用F，则E=1700−max(F−1200,0)；两环境等权总收益严格超过无观测固定续2940A需F<1260A（整数至少省141A），超过固定停2900A需F<1300A（至少省101A），低环境追平无观测停止1700A需F<=1200A（省至少200A）。这些是假定成本下降而决策及高环境结算不变的条件界限，不是改图实测。原适应安装935比固定续763高172A、比固定停743高192A，费用问题不能靠调决策阈值解决。
- 下一步优先检查单一活动根、连续真实履约并在VM续体携带实际累计收入的可行性，以消除双根安装/外部CAS交接/专用历史记录费用。需同时构造同样单根的固定续/停及必要等信息成本消融，逐项计入所有安装、执行、观测与存储，保持B37c两环境及原任务、资源契约、阈值，明确失去跨根历史持久性，不能以双根旧固定臂作为唯一对照。先核对图结构及类型约束再冻结具体协议；不新增原语、不提供额外收入，不修改规则寻胜。尚未实施或原生验证，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37e 单活动根结构优化（冻结）
- 固定B37c两环境（启动1700/1200A，第二支付1000/1500A）、原64行源、三任务nonce/tag/版本/价格、128到期与无补资。单根适应臂复用原付费直读生产图，将已不参与直读选择的U32寄存器95作为累计真实收入，90为已完成项数；第一笔真实a_credited经原非零检查后直接随续体进入下一项，第二笔累加后用既有resource-status分解Q，原256A阈值不变，第三项后正常终止。循环硬上界3，不用持久历史Write/Read、外部CAS交接或额外安装；只有连续活动期间历史有效，不宣称跨根恢复。对照为同样单根、原turnover_fixed_root(false)只改变循环上界2/3的固定停/续；另两等信息成本消融仅改原末端EqU32比较操作数，与B37d一致。每环境五臂10轨迹，真实根安装/续体/全部费用、逐笔正确产物与结算、真实读时Q/E、到期与最终earned、完整快照及审计复演；无外部根切换、无专用历史键读写。低环境在成本下降后可能达到原阈值，不预设不同动作或净收益符号，不调额度或阈值救结果；与B37c/d双根结果只作结构对照，不当作唯一基线。待实现/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37e 验收与 B37f 更低资源配对（冻结）
- [B37e CI #47513585628](https://github.com/iFrankStudio/OCEE/actions/runs/47513585628/job/145654097358) @076700c：原生1/1 (8.53s)，10条新轨迹精确复演，B37d回归1/1 (8.17s)。[证据](./experiments/E001/evidence/B37e-resource-fulfillment-single-root-native.txt)。单活动根三信息臂安装518A、第二支付前缀878A、资源读取前907A，0交接、0历史键读写。真实step10完整JSON同为{"a_available":1993,"capacity":262144,"used":8313}，Q/E分别793/1200、293/1700；未修改256阈值，两个环境均继续。适应全成本1135A，较双根同三项1588A少453A（28.5%）；双根低环境停止1400A变单根继续1135A，实际持久余额1500→1800A，但单根固定续891A、固定停710A，最终1300/1800与1200/1700A，适应不超固定续。等费强续1135A、强停941A，最终分别同续/停。单根失去跨根收入历史持久性，未检验真正重启；旧日志writer字段仅比较夹具hash，不代表单根安装。未执行全workspace，已恢复手动CI。
- B37f：原B37e高环境1700A/第二支付1000A保持；另独立低环境启动750A、第二支付1950A（总买方2250A），同三任务及原根hash五臂。选择依据冻结实际费用，预测两环境同总观测1993A、低环境Q=0,E=1993A，保持阈值256，适应高续/低停。预测高环境不变，低环境适应1959A、单根固定续2109A、固定停2150A、等费强续1865A、强停1959A（前提真实费用不变且无截尾）。预期等信息成本下决策边际收益重新出现但整体仍未必优于低成本固定臂。750A须承担真实安装与第一笔之前费用，不因Gas失败补资或改环境；保留实际完整JSON、付款/费用/余额/重放与根hash，原B37e两环境永久保留，不把后验预算选取当盲测或普适证明。只检验现有结构在更强稀缺条件下的机制边界，不新增世界能力，不调阈值。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37f 验收与 B37g 决策成本摊销（冻结）
- [B37f CI #47514267464](https://github.com/iFrankStudio/OCEE/actions/runs/47514267464/job/145656176898) @5cbba36：原生1/1 (6.60s)，10轨迹精确复演，B37e回归1/1 (6.60s)。[证据](./experiments/E001/evidence/B37f-resource-fulfillment-single-scarce-native.txt)。五根不变；三信息臂step10同完整JSON{"a_available":1993,"capacity":262144,"used":8313}，高/低Q/E=793/1200、0/1993，低环境首笔前未Gas失败。高环境适应/固定续/固定停/强续/强停最终1300/1300/1200/1300/1200A，低环境1959/2109/2150/1865/1959A，10/10条件预测一致。边际决策收益高+100、低+94A，整体仍不胜低成本固定续；恢复手动CI。
- 条件成本界限：同三任务、初始S、首二笔累计C，若全费用及成功支付不变，适应停E=C−max(941−S,0)，固定续E=C+100−max(891−S,0)；固定续至少多100A（当S>=941），低S时至多多150A。适应续费用1135>891亦弱劣固定续，故在这些费用前提下仅改变S或收入、阈值不可能使三任务适应根胜过固定续。此为条件推导，不覆盖Gas截尾或计费变化。
- B37g 冻结：测试一次感知能否服务多项同质可选任务，使信息成本摊销。严格复用B37f高低环境启动1700/750A、首二价200及1000/1950A、原源/原前三任务；在第三后追加nonce[4;16] tag5、nonce[5;16] tag9同版本7各100A，共5项，买方1500/2450A。单活动根、原256阈值、原单次实际资源读取和收入累计均不变；仅将适应/等费根future_header硬上界3改5，第二次支付后的原决策若继续则剩余同质三项全部直读生产，不再观察，第三项及以后通过原single_next回到有界循环（到上界退出），固定续上界5、固定停仍2；五臂10轨迹。同样完整真实审计、根hash、费用、资源观察、支付、到期与复演。依据B37f固定续每额外任务181A，预测固定续总1253A，低环境最终1947A；若适应停仍941A，则低1959A，较固定续仅多12A；高若适应全费用<=1700则最终1500A且追平固定续。固定停低2150A，高1200A；两环境人为等权适应总3459A、固定续3447A、固定停3350A只是条件预测，微小差距可能被图变化抵消；不因失败增加任务或调阈值。检验批次条件下的总成本净优势而非逐任务动态决策，任务批次/阈值由研究者规定，不声称一般策略或学习。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37g 验收与 B37h 强固定策略交叉验证（冻结）
- [B37g CI #47514503396](https://github.com/iFrankStudio/OCEE/actions/runs/47514503396/job/145656914555) @40aad04：原生1/1 (4.84s)，10轨迹精确复演，B37f回归1/1 (4.64s)。[证据](./experiments/E001/evidence/B37g-resource-fulfillment-batch-native.txt)。批次三信息臂安装519A（图多4B，实费+1A）、step10同完整JSON{"a_available":1992,"capacity":262144,"used":8317}，Q/E=792/1200、0/1992；观察成本前缀908A，保留原256阈值，高续5项低停2项。全费用适应续/停1525/942A，固定续/停1253/710A；高五臂最终1500/1500/1200/1500/1200A，低1958/1947/2150/1675/1958A。冻结费用条件预测低适应1959偏1A，实际1958如实保留；等权总3458>3447及3350，较固定续多11A、固定停多108A。等信息成本边际决策收益高300A、低283A。首次在B37系列指定两世界全成本持久收益上超两种全续/全停基线；高环境实际仍多花272A临时额度，仅到期后持久指标追平，低环境较固定停仍少192A。不能推断任意世界分布、单世界支配或开放演化；未比较固定部分续产、仅历史或仅总额的廉价策略。工作流恢复手动。
- B37h 冻结：保留B37g原两世界与五根，独立补全启动S∈{1700,750}、第二价格∈{1000,1950}的2×2四世界，原5任务、价格、源、买方有限总额、到期及原阈值均不变。新增低成本固定只再履约1/2项根（原固定直读根循环上界3/4），其余不改；四世界×七臂28轨迹。核对所有根hash（原五根必须不变）、完整实际观察、正确产物/支付、所有费用、到期及精确复演。按B37g实际费用与原三任务固定费用，固定可选数0/1/2/3的预计总费用710/891/1072/1253，最终E=C+100k−max(F−S,0)；高S每臂E=C+100k，低S分别E=C,C−41,C−122,C−203。四世界等权预测固定四种总6700/6818/6856/6894A，适应高续低停总6916A（仅多22A于固定3）；若实际费用、支付或图变化则保留真实偏差，绝不调参数求胜。记录同一累计收入C而不同S的决策差异，证明仅C不能唯一决定这组适应动作，但不声称完整反馈历史不可区分或已跑廉价历史/总额策略；那些需另行消融。此为前两世界结果后设计的因子交叉，非独立盲测；比较等权指标及每世界结果，不把人为分布当普适优势。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37h 验收与 B37i 廉价信息消融（冻结）
- [B37h CI #47515462630](https://github.com/iFrankStudio/OCEE/actions/runs/47515462630/job/145659893470) @9f21c85：原生1/1 (22.02s)，28轨迹精确复演，B37g回归1/1 (8.20s)。[证据](./experiments/E001/evidence/B37h-resource-fulfillment-factorial-native.txt)。原五根hash及费用不变，固定部分续根费用891/1072A，固定0/1/2/3项四环境等权总6700/6818/6856/6894A，适应6916A，原预测吻合。高S适应最终1500/2450A，低S1008/1958A；低S仍比固定停少192A，高S比固定全续多耗272A临时额度。四世界同一收入在两S下动作相反，资源JSON总量1992/2942/1042/1992A，第一及第四完整JSON相同而动作相反；仅观测该次总量或仅累计收入不能完全复制全部动作，但廉价近似策略可能获得更高净收益。恢复手动CI。
- B37i 冻结：在B37h原四世界、原5项、单根、无新增世界能力下，新增四种较廉价信息对照。以原批次适应根为祖先：总额臂仅去掉真实收入累加、分解Q及其比较，保持第二笔支付后真实resource-status读取，直接比较已解码a_available>=1800或>=2400（两个阈值由B37h观测分布预选，意在分别让匹配中间总额组全续或全停，不按运行结果调阈值）；收入臂保留真实前两笔累计收入，去掉resource-status与分解，直接C>=1675或C<1675继续三项。所有臂原生产图、次数上界、结算与退出规则保持，所有安装与VM/调用费用计入。四世界×四新臂16轨迹，原B37h回归；预计总额臂最多正确匹配原动作3/4（仅当新前缀费用仍使同总额中间组同值且两极在阈值两侧），收入臂2/4，实际净收益不预设；资源感知不要求胜出。核对真实观察、累积收入（独立审计）、选择及支付、全成本、最终earned、根hash、精确复演；若廉价臂动作不同于预期亦保留，不改阈值。此为既有数据引导的消融，不是盲测或自动发现阈值；早期启动余额观测策略尚未比较。G0 GO/G1,G2 NO-GO，待实现/原生。


### 2026-12-05 — B37i 验收与 B37j 前置资源观测对照（冻结）
- [B37i CI #47515732472](https://github.com/iFrankStudio/OCEE/actions/runs/47515732472/job/145660735368) @3bcc856：原生1/1 (11.98s)，16轨迹精确复演，B37h回归1/1 (19.44s)。[证据](./experiments/E001/evidence/B37i-resource-fulfillment-cheap-information-native.txt)。总额臂安装492A，读取前879A、续/停1487/907A，四世界B=2021/2971/1071/2021A；两个阈值匹配原动作3/4。收入臂安装441A、续/停1416/833A，匹配2/4。四环境等权最终总额1800/2400臂6706/6686A，收入>=/<1675臂均6551A，低于原适应6916A及固定全续6894A。原七根回归不变，未调阈值。恢复手动CI。廉价信息对照限于第二次结算后总额和累计收入，不能排除更廉价的早期观测。
- B37j 冻结：保持B37h四世界及五任务，新增一个前置观测策略，基于原固定全续直读根（循环上界5）；在首次生产前，活动根入口用已有ReadBinary读取真实/sys/resource-status，验证成功并解析a_available；与预设700A阈值比较，>=700记1、否则记0，使用原直读路径中未用于选择的U32寄存器95携带该决策，真实第二笔支付后依据标志继续剩余三项或正常停止。计入安装/观测/执行/存储全部费用；不累积收入、不在结算后读取余额、不新增世界能力、不读取隐藏初始配置。700来自原高低S差及预估安装约500A，并非优化搜索，预计高续低停但实际费用/观测值不预设，任何Gas/截尾/错误如实保留。四新轨迹及B37h回归，核对首次支付前真实观测、决策、正确产物、支付、全费用、到期与精确复演。可能优于完整感知，因为该契约初始持久收入为0且临时额度不补充，在首次付费读取时总量可区分初始资源。若胜出则完整感知非本夹具必要，保留此前所有结果；后续再检验早期信息过期、相同启动不同中途资源消耗的因果条件。研究者设计阈值/规则，非自学。G0 GO/G1,G2 NO-GO，待实施/原生。


### 2026-12-05 — B37j 验收与 B37k 运行期额度到期反事实（冻结）
- [B37j CI #47516116162](https://github.com/iFrankStudio/OCEE/actions/runs/47516116162/job/145661921998) @78b0d68：原生1/1 (2.76s)，4轨迹精确复演，B37h回归1/1 (18.33s)。[证据](./experiments/E001/evidence/B37j-resource-fulfillment-early-information-native.txt)。前置根e226f67安装455A，真实step4读取费用前缀461A，无收入，余额1239/289A；原700阈值高续低停，动作4/4与完整适应相同。第二笔支付前缀841A，续/停总费用1417/864A，四世界最终1500/2450/1086/2036A，等权7072A，比完整感知6916多156A，较最强固定6894多178A。故完整资源组成推断在原静态夹具并非必要，B37g-i的相对优势不再是最强对照优势，原结果不撤除但解释收窄。前置根更低安装、执行成本，单活动根无需中途观测。恢复手动CI。
- B37k 冻结：只用原B37g高环境启动1700A、第二价1000A、原5项、128到期和四个原根（完整适应0、前置11、固定全续1、固定停2），同一世界分别连续执行及在真实第二笔付款动作之后、下一VM tick之前由宿主以原tick(None)暂停到step129。暂停不写状态、不补资、不发新输入；核对原续体、反馈、对象及付款不变，空tick零费用、已真实到期的剩余Q及独立账本；恢复原活动根，记录完整原生反馈、真实观察时刻及行为，完整审计及快照精确复演。8轨迹。冻结条件预测：连续四臂最终1500/1500/1500/1200A；暂停时若原费用前缀/路径保持，完整适应第二付前缀879A，剩821A真实到期，恢复后读取Q=0并停止，最终1200−(942−879)=1137A；前置原标志仍继续，前缀841A、859A到期，最终1500−(1417−841)=924A；固定续前缀692A，最终939A，固定停最终1182A。两环境等权适应2637A，前置2424A，固定续2439A，固定停2382A。不得按预期替换实际数据；如延续不合法、截尾、费用变化，保留失败，不改变根、阈值、契约。宿主暂停为因果时序干预，不是个体自行等待或未知外部负载；原前置观测在两臂相同，可能过期。仅检验完整感知是否在真实到期引起的运行期变化下有新增价值，不声称充分覆盖动态世界或真正自主适应，之后仍需比较廉价相位/后期总额与前置+再观测等强基线。待实施/原生，G0 GO/G1,G2 NO-GO。


### 2026-12-05 — B37k 验收与 B37l 相位/后期总额强对照（冻结）
- [B37k CI #47518937566](https://github.com/iFrankStudio/OCEE/actions/runs/47518937566/job/145670695909) @fa976f1：原生1/1 (4.44s)，8轨迹精确复演，B37j回归1/1 (2.26s)。[证据](./experiments/E001/evidence/B37k-resource-fulfillment-expiry-native.txt)。四根hash、全部费用及支付前缀不变。暂停至129时实际到期821/859/1008/1008A，空tick零费、续体/反馈/返回/对象/托管完全不变。完整感知在step130真实读到1171A、Q=0并停止；前置仍按step4的1239A观测继续。连续最终1500/1500/1500/1200A，跨期1137/924/939/1182A（完整/前置/固定续/固定停），8/8预测一致。两世界等权2637/2424/2439/2382A；完整比前置多213A，但单一跨期世界仍比固定停少45A。宿主暂停非自主等待，未证明未知环境动态或通用策略。恢复手动CI。
- B37l 冻结：沿用B37k高S1700A/第二价1000A的连续与跨期两轨迹，以及原B37f低S750A/第二价1950A连续轨迹（同5项B37g配置），追加高S1700A/第二价1950A跨期，构成四世界。比较完整感知0、前置11、原廉价后期总额7（>=1800）/8（>=2400）、固定续1/停2、新相位根12。相位根以原固定全续根为祖先，第二次真实支付后仅调用原WorldCall::Observe，按已知128期限读取返回JSON step（复用B36f解码及状态验证），step<128继续三项，否则正常返回；不读取累计收入、不读取资源状态、不依据隐藏配置。相位阈值为既有世界契约，不是学习结果；低S提前耗尽时预计相位继续错误，高收入跨期预计总额阈值1800仍可能继续，保持原阈值不调。四世界×七臂28轨迹；复用B37k实际到期干预及完整审计，核对各原根hash、Observe真实响应、真实费用、正确付款、到期与重放；若失败保留。目的为排除单一已知相位或后期余额廉价解释，而非声称排除所有组合；前置+相位组合仍可能胜出，后续应实际比较。无自主学习或开放式演化证据，G0 GO/G1,G2 NO-GO，待实施/原生。


### 2026-12-05 — B37l 验收与 B37m 组合对照及代数精简（冻结）
- [B37l CI #47527224267](https://github.com/iFrankStudio/OCEE/actions/runs/47527224267/job/145696348388) @6b49b2a：原生1/1 (15.69s)，28轨迹精确复演，B37k回归1/1 (4.41s)。[证据](./experiments/E001/evidence/B37l-resource-fulfillment-phase-controls-native.txt)。四世界按冻结顺序，完整/前置/总量1800/总量2400/固定续/固定停/相位最终分别为1500/1500/1500/1200/1500/1200/1500、1137/924/1144/1144/939/1182/1128、1958/2036/1713/1993/1947/2150/1758、2087/1874/1814/2094/1889/2132/2078A。等权总6682/6334/6171/6431/6275/6664/6464A，完整优势仅18A（相对固定停）。相位真实Observe payload前两字段[9,2062]、[129,1179]、[9,2062]、[129,2129]；相位只读取step，低S提前耗尽仍续，已到期后停止，费用前缀838A，续/停1442/889A。总量与相位单独均不能重现四世界全部动作。宿主干预、选择性环境及人为等权不变，不声称普适优势。恢复手动CI。
- B37m 冻结：原B37l四世界、任务/规则不变，新臂13为前置+相位组合：复用前置根11原700A阈值及真实启动读取，第二次真实支付后仅在前置标志为1时调用B37l原相位Observe解码，step<128才继续；前置标志0直接退出。不累计收入，不在后期读余额，不新增世界能力；预计四世界动作全匹配完整感知，但安装/实际执行费用可能使其优劣改变。新臂14为代数精简：原批次适应根0保留收入累计和真实后期resource-status读取，将max(B−C,0)>=256的分解及balance_pack两个分支替换为单个有界有符号比较B−C−256>=0（在本夹具的U32小量域成立），不改阈值、不改变生产图。两新臂四世界8轨迹，原B37l回归；真实费用/观察（组合低标志不调用Observe）、收入及根hash/结算/到期/复演完整审计。比较原0与新14的决策与全费用，不宣称相同观察余额（安装改变）；若行为差异、失败保留，不调整阈值。目标是避免把可由组合廉价机制重现的策略称为独特能力，同时验证原推断是否存在不必要的工程成本。两新策略均为研究者编写，非自主优化或学习；G0 GO/G1,G2 NO-GO，待实施/原生。


### 2026-12-05 — B37m 验收与 B37n 未知额度期限反事实（冻结）
- [B37m CI #47528485277](https://github.com/iFrankStudio/OCEE/actions/runs/47528485277/job/145700225186) @bfc86ce：原生1/1 (7.24s)，8轨迹精确复演，B37l回归1/1 (23.19s)。[证据](./experiments/E001/evidence/B37m-resource-fulfillment-combined-compact-native.txt)。组合臂13安装554A、首读前缀560A、高S读取1140A、低S190A；高S正常续/到期停费用1568/1015A，第二付前缀940A，最终1500/1125/0/2075A；低S750A真实Gas耗尽，0项结算、0持久算力，故未实现预期4/4动作，保留失败，不救资。组合总4700A，三条完成轨迹才与原适应动作一致。精简臂14安装496A（原519）、第二付前缀856A（原879）、后读前缀885A（原908），续/停1497/914A（各省28A）；四世界动作与原0一致，最终1500/1142/1986/2092A，等权6720A（较原+38、较原最强固定停+56）；两跨期读取总量1171/2121A、Q=0不变，正常高低匹配总量2015A；原根回归不变。精简只在小值U32域保证等价，非个体自主优化；组合的Gas失败证明启动成本是真约束，但不排除更紧凑组合。恢复手动CI。
- B37n 冻结：保留原B37k高S1700A、第二价1000A、5任务/源/支付、原根14/13/12/1/2，改变既有Config.epoch_length而不改世界内核或根。四环境(epoch_length,宿主恢复step)=(64,65),(128,65),(128,129),(256,129)；在真实第二笔付款后用空tick暂停至指定step（不读写隐藏状态、不补资、保持续体与反馈），正常执行至结束，然后空tick到真实第一次到期之后。两组相同恢复step但真实期限不同；真实观察响应、费用、失效额度、账本、根hash、快照审计及精确复演完整记录。适应根不接收期限，组合/相位保持原128知识；新期限仅测试对原常量假设的跨配置稳健性，非同契约中未知外扰。真实到期前独立账本Q=max(S−fees,0)，到期时记录剩余Q并从总量中扣除，若恢复时尚未到期则仍正常消费Q，不能因暂停而假定已过期；程序行动上界需与真实期限/恢复窗口匹配，不为失败放宽。冻结条件预测（原费用/成功支付不变）：精简14四环境1142/1500/1142/1500A，组合13为872/1500/1125/1200A，相位12为875/1500/1128/1200A，固定续939/1500/939/1500A，固定停1182/1200/1182/1200A；等权5284/4697/4703/4878/4764A。若提前截尾、费用变化或观测step偏差如实保留，不调期限/阈值追结果。四世界×五臂20轨迹与B37m回归。检验不依赖绝对时间常量的资源推断，而非宣称相位感知在知道真实期限时仍无效；仍为预设策略、人工干预及选择性环境，G0 GO/G1,G2 NO-GO，待实施/原生。

### 2026-12-05 — B37n 首轮环境构造失败与 B37n-r1 限定夹具修订
- [首轮 CI #47533150957](https://github.com/iFrankStudio/OCEE/actions/runs/47533150957/job/145714615442) @d2e79ab：B37m 回归1/1成功（5.16s）；B37n 首个64-tick世界在构造时 BadRequest，0条B37n轨迹完成。[原始失败摘要](./experiments/E001/evidence/B37n-unknown-expiry-first-failure.txt)。生产 `with_table_escrow` 明确限制 epoch_length==128；非个体策略失败，也非有效反事实结果。原始冻结协议不能在既有合法构造范围内执行。
- B37n-r1 修订：不放宽生产构造器、不改变世界执行代码或任何个体根。仅在测试夹具中，先断言64/256配置仍被构造器拒绝，以合法128配置建立完全相同的世界；在step=0、未授予额度、空审计、首次tick及首次快照之前，将夹具config.epoch_length设为冻结值。其余四环境、五根、任务、价格、恢复时刻、预测、费用/到期独立账本、精确复演均不变。此为明确的**构造契约外开发反事实**，不得称为生产环境已支持任意期限，也不得将修订后的运行混作原协议成功。暂停阶段仍不改状态、不补资。测试失败原样保留。待原生验收；G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B37n-r1 原生验收与 B37o 到期×收入交叉强对照（冻结）
- [B37n-r1 CI #47533393620](https://github.com/iFrankStudio/OCEE/actions/runs/47533393620/job/145715386878) @5a0772b：原生1/1 (10.34s)，20轨迹精确复演，B37m回归1/1 (4.08s)。[原生证据](./experiments/E001/evidence/B37n-r1-unknown-expiry-native.txt)。四世界(64/65,128/65,128/129,256/129)按冻结顺序，14/13/12/1/2最终持久A分别1142/872/875/939/1182、1500/1500/1500/1500/1200、1142/1125/1128/939/1182、1500/1200/1200/1500/1200；等权5284/4697/4703/4878/4764A，20/20条件预测一致。精简根真实后读1171或2015A，分别在step66/130返回；到期臂第二付后剩余844A真实失效，未到期臂暂停不扣额度，续体/反馈/对象/托管保持。相位/组合根在同恢复时间的两世界动作相同，误续64期限、误停256期限。首轮构造拒绝保留；修订64/256为开发夹具契约外配置，不证明生产可配置期限或自主学习。原根及内核未改。尚未在这些期限反事实中比较廉价后期余额阈值。
- B37o 冻结：沿用B37n-r1四组期限/恢复时刻、启动1700A、原首价200A与三可选项各100A、64行源、相同任务、同一genesis夹具及原独立账本。交叉第二价1000/1950A（均既有值），八世界比较原根14（精简组成）、7/8（后期余额>=1800/2400）、1/2（固定全续/停），40轨迹及B37n-r1回归。禁止修改根、阈值、环境时点、世界规则；记录全额观察、实际付款/费用/失效、产物、快照及审计精确复演。条件预测：根据B37m/n与B37i/l实际费用，根14在到期/未到期×低/高收入分别1142/2092及1500/2450A；根7为1144/1814及1500/2450，根8为1144/2094及1200/2450，固定续939/1889及1500/2450，固定停1182/2132及1200/2150。八世界等权14368/13816/13776/13556/13328A（前提费用、付款和观察阈值不变；如有偏差照实记录）。后期总量高收入已到期可能大于低收入未到期（旧观测约2122>2021A），故单一单调余额阈值无法同时正确分类两者；仍不排除更低成本的其他非单调或组合策略，不宣称任意世界分布优势。四个时序条件×两个收入条件并非八个统计独立样本，且两期限仍是构造契约外开发反事实；无自主学习、开放演化或E001正式结果，G0 GO/G1,G2 NO-GO。待原生验收。

### 2026-12-05 — B37o 原生验收与 B37p 同一观察反事实（冻结）
- [B37o CI #47533685011](https://github.com/iFrankStudio/OCEE/actions/runs/47533685011/job/145716293739) @3736e87：原生1/1 (30.55s)，40轨迹精确复演，B37n-r1回归1/1 (15.51s)。[原生证据](./experiments/E001/evidence/B37o-expiry-income-cross-native.txt)。八世界五臂等权14368/13816/13776/13556/13328A，40/40冻结条件预测一致。原14读时余额按到期低/高、未到期低/高为1171/2121/2015/2965A，廉价7/8两根为1172/2122/2021/2971A，廉价高收入已到期2122>低收入未到期2021，单调余额阈值不能复现四种决策。精简14比最强廉价7多552A，但到期低/高臂仍各比固定停少40A；不证明任意分布优势。生产构造器仍仅接受128；64/256是genesis夹具契约外反事实。
- B37p 冻结：检验不限于单调阈值的单次余额观察混叠，并补全固定部分续产对照。保持原启动1700A、首价200A、三可选项各100A、同64行源/任务/世界规则/根及全部既有阈值；两配对分别为同恢复时刻65下(epoch=64,第二价1849)与(epoch=128,第二价1000)，同恢复时刻129下(epoch=128,第二价1849)与(epoch=256,第二价1000)。1849=1000+(2021−1172)来自B37o真实廉价观测差额，保持四位报价；不是盲测，不能据此宣称独立泛化。七个既有根14/7/8/1/2/5/6，共28新轨迹；原B37o回归。预期7/8各自同一配对的真实观察完整JSON均为{"a_available":2021,"capacity":262144,"used":7898}，且观察时点相同；14预计已到期2020A、未到期2015A，真实Q为0或正值。记录同根实际观察字节、时点、Q/E、全部付款、费用、过期资源、最终持久A和精确复演，不因未匹配调价。若旧费用和执行不变，已到期/未到期各臂最终A预测为1991/1500、1713/1500、1993/1200、1788/1500、2031/1200、1950/1300、1869/1400，两配对等权总6982/6426/6386/6576/6462/6500/6538；部分续产费用基于B37h的891/1072A及共同第二笔前缀692A，若不一致保留实测。仅在同一观察（以及相同观察时刻）下任何确定性无历史策略必给相同动作；先前付款反馈不同，不能声称完整历史相同或排除有记忆策略；不增加自主性结论。继续保留构造契约外及研究者预写策略边界，G0 GO/G1,G2 NO-GO。待原生验收。

### 2026-12-05 — B37p 验收与 B37 收束，B38 反馈驱动策略修订
- [B37p CI #47534027623](https://github.com/iFrankStudio/OCEE/actions/runs/47534027623/job/145717339129) @4927cbb：原生1/1 (20.99s)，28轨迹精确复演，B37o回归1/1 (31.12s)。[原生证据](./experiments/E001/evidence/B37p-expiry-observation-alias-native.txt)。两配对在step66/130的廉价根7/8完整JSON均为{"a_available":2021,"capacity":262144,"used":7898}；两根各自到期与未到期动作相同。精简14在到期/未到期实际读2020/2015A，依真实累计收入2049/1200A，判断Q=0/815A，实际2/5项结算。七臂等权6982/6426/6386/6576/6462/6500/6538A，28/28冻结预测一致，最强固定续比14少406A。到期臂14最终1991<固定停2031A。配对为依据已有实测构造，非独立盲测；只证明单次相同观察（时刻也相同）不足以复制不同动作，不排除其他历史策略；64/256仍为构造契约外夹具。恢复工作流手动。
- 收束B37：预设资源决策的条件因果证据已充分用于下一阶段；不继续以人工调整阈值和反复变换环境作为主要进展。进入[B38反馈驱动策略修订](./experiments/E001/DEV-B38-POLICY-REVISION.md)，以已存在的VM RewriteOp、实际EXEC、内容寻址及CAS工具登记为基础。先冻结B38a最小机制协议和失败判据，再实现真实校准与修订；尚无B38原生结果，不宣称个体已自主学习或创造策略。G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B38a.1 真实校准区间（冻结与实现）
- [协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：合法128契约，同根、真实100/400A唯一校准支付，VM两次付费资源观察与真实付款反馈计算D=B0+P−B1及max(D−P,0)，独立按审计区间验证，费用全记账并精确复演。旧256阈值工具实际安装但尚不改写或执行。仅验证反馈足够辨认区间支出，非完整自修订；待原生、G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B38a.1 验收及 B38a.2 候选实际生成（冻结与实现）
- [CI #47535660465](https://github.com/iFrankStudio/OCEE/actions/runs/47535660465/job/145722358264) @27c4460：B38a.1原生1/1 (1.35s)，两轨迹精确复演，B37p回归1/1 (20.68s)。[证据](./experiments/E001/evidence/B38a1-paid-calibration-native.txt)。step4→8，B0=11464，B1=11355/11655A，真实支付100/400A，D=209A与独立审计完全相符，VM返回109/0阈值；安装530A、全费782A、失效11218A、最终100/400A。旧工具同hash，尚未改写。
- [B38a.2协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：以同校准根的报告尾部扩展实际读取、VM十进制编码及RewriteOp、内容寻址写入、真实EXEC(q=64)验证及CAS工具登记；两价格不变，候选阈值由实测产生。单点核验、不含未来履约及完整消融，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B38a.2 验收及 B38a.3 反馈消融（冻结与实现）
- [CI #47536286125](https://github.com/iFrankStudio/OCEE/actions/runs/47536286125/job/145724358031) @3ecf5a3：a.2原生1/1 (2.46s)，2轨迹精确复演，a.1回归1/1 (1.36s)。[证据](./experiments/E001/evidence/B38a2-paid-policy-revision-native.txt)。同根ab45e2c，D=209A；100/400支付真实生成1595c34/ed48ee5（109/0），验证及CAS均成功，安装986A，全费1696A，失效10304A，最终100/400A。较a.1多914A，尚无后续生产收益。真实反馈后执行工具改写成立，尚缺因果消融与实际登记后执行。
- [B38a.3](./experiments/E001/DEV-B38-POLICY-REVISION.md)：完整、禁改写、缺末次观测三臂×两价格，保留旧根/历史测试。三臂均通过真实登记读后EXEC(q=64)，缺证据不伪造值，不新增世界能力。全成本及失败均保留；待原生。仍非后续实际履约或开放演化，G0 GO/G1,G2 NO-GO。

### 2026-12-05 — B38a.3 验收及 B38a.4 真实履约（冻结与实现）
- [CI #47537124755](https://github.com/iFrankStudio/OCEE/actions/runs/47537124755/job/145726929798) @c677958：a.3原生1/1 (5.80s)，6轨迹精确复演，a.2回归1/1 (1.74s)。[证据](./experiments/E001/evidence/B38a3-feedback-causal-native.txt)。完整臂实际D=211A、阈值111/0、候选ff81556/ed48ee5，均验证并CAS采用；登记后q64低拒高允。禁改写D同为211，缺反馈无测量，两臂均保留旧256且拒绝；六条均真实登记读取后EXEC。安装1138A，完整/禁改写/缺反馈全费1921/1462/1416A，最终100/400A，完整多459/505A费用。因果门为研究者布尔消融，诊断输入非实际额度；无实际后续经济结果。
- [B38a.4协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：新根以实际资源观测和首笔信用计算Q，登记版本EXEC直接控制第二真实履约。三臂两价格×连续/跨期12轨迹，合法128契约、无补资，所有成本/真实失败保留。新增独立topic，不改旧测试或生产内核；待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38a.4 原生验收及 B38a.5 紧凑调用 ABI（冻结与实现）
- [CI #47537658167](https://github.com/iFrankStudio/OCEE/actions/runs/47537658167/job/145728592817) @66a0367：a.4原生1/1 (13.99s)，12轨迹精确复演（3条真实Gas），a.3回归1/1 (5.42s)。[证据](./experiments/E001/evidence/B38a4-live-policy-native.txt)。完整根D=214A，真实候选114/0，三臂连续均2项，最终200/800A；低价跨期三臂实际Q=0、均未完成EXEC决策、Gas余1A（到期后各耗99A）；高价跨期完整采用0阈值后实际续产2项、最终440A，禁改写/缺反馈实际拒绝仅1项、最终224A。跨期高价后续费360/176/176A；连续全费2529/2070/2025A，完整多459/504A，安装均1443A。四世界等权1441/1225/1225A，相对两消融+216A；临时额度承担修订费，宿主暂停，未排除固定续/停、直接使用测量不改写等更廉价策略，不证明开放演化或普适净收益。
- [B38a.5协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：现有策略工具与调用端改用有界u16LE，保留阈值语义与原改写机制、三臂两价两时序及账本。原a.4根与轨迹回归，新12轨迹验证表示成本是否为低价Gas的可缓解原因。非个体自优化，待原生；G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38a.5 验收及 B38a.6 强基线（冻结与实现）
- [CI #47595476322](https://github.com/iFrankStudio/OCEE/actions/runs/47595476322/job/145911330360) @0580c64：a.5原生1/1 (23.36s)，12轨迹精确复演（3条真实Gas），a.4回归1/1 (24.56s)。[证据](./experiments/E001/evidence/B38a5-compact-policy-native.txt)。三臂低价跨期实际EXEC拒绝但后续Gas余3A；高价跨期最终498/282/282A，连续200/800A不变；等权1501/1285/1285A。安装1341A，连续全费2539/1910/1865A（完整较a.4多10A），高价跨期后续费302/118/118A（较a.4各省58A）。真实候选114/0；ABI精简为研究者实施，非自主优化。
- [B38a.6协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：新增直接测量后比较而不改写、固定续、固定停三廉价强基线，使用原两价两时序同任务和独立账本、真实支付、失败及精确复演。各策略在前置工作完成后按冻结边界暂停，不声称同指令位置。原a.5回归，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38a.6 首轮部分证据与固定根任务数修正（冻结）
- [CI #47595867983](https://github.com/iFrankStudio/OCEE/actions/runs/47595867983/job/145912601911) @9d9569e：a.5回归1/1 (23.04s)；a.6失败 (6.68s)。[失败与部分轨迹原始证据](./experiments/E001/evidence/B38a6-strong-baselines-first-failure.txt)。直接臂四轨迹正常返回、精确复演，D=212A、实际决策续/停/续/续（价格100连续/跨期、400连续/跨期）；最终200/35/800/546A，等权1581A，相较a.5完整1501A多80A；连续全费1092A vs2539A，安装620A，低价跨期消耗65A后正常退出，高价跨期消耗254A后两次结算。此为完整测试失败前已输出的四轨迹，非整组验收；支持单一阈值的直接反馈更经济，不证明其他环境。
- 失败原因：复用single_resource_fulfillment_root(mode,1)时遗漏B37的两个必选任务假设，固定续/停实际循环上限3/2，而本协议需要2/1。固定续四条错误配置轨迹中三条Conflict、一条Gas，固定停在第二offer断言失败；保留全部日志，不用于有效基线比较。a.6-r1仅校正新实验固定根future_header的RepeatBounded limit为2/1，明确断言旧上限3/2，验证新根；不改直接根、价格、环境、暂停边界、计费、历史B37或a.5根/测试、验收标准。原全部12轨迹重跑，a.5定向回归。若失败保留，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38a.6-r1 验收、B38a 收束及 B38b.1 跨根记忆（冻结与实现）
- [CI #47596084207](https://github.com/iFrankStudio/OCEE/actions/runs/47596084207/job/145913258057) @984a408：a.6-r1原生1/1 (8.83s)，12轨迹精确复演（固定续低价跨期真实Gas），a.5回归1/1 (23.23s)。[证据](./experiments/E001/evidence/B38a6-r1-strong-baselines-native.txt)。直接臂不变D212、全费1092/903/1092/1092A、最终200/35/800/546A；固定续340A安装，连续全费710A、最终200/13/800/601A，低价跨期Gas；固定停529A全费，最终100/82/400/382A，全部正常。四环境等权直接1581、固定续1614、固定停964A，a.5完整1501A。单阈值改写无独立经济优势；直接反馈低价正常退而固定续Gas，不能说固定续普适占优。跨期不同前缀和人为等权限制保留。
- [B38b.1协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：进入跨活动根持久记忆复用，代码工具与等价持久数据两臂对照；真实写入/登记/读取消费、付费active切换清空旧续体，真实Q与第二支付。新8轨迹，原a.6-r1定向回归。非自主切根或结构创新，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38b.1 验收及 B38c.1 实测结构搜索（冻结与实现）
- [CI #47596689881](https://github.com/iFrankStudio/OCEE/actions/runs/47596689881/job/145915221530) @ad2284e：b.1原生1/1 (14.99s)，8轨迹精确复演（代码低价跨期真实Gas至0），a.6-r1回归1/1 (8.98s)。[证据](./experiments/E001/evidence/B38b1-persistent-handoff-native.txt)。数据/代码D均209A，实际记忆写入、根切换6A清空旧续体及返回、真实消费读后生产；连续低/高200/800A，跨期低19/0A、高532/477A（数据/代码），等权1551/1477A。安装1128/1714A，writer前缀1412/2621A，连续全费1686/2950A，跨期高消费268/323A，数据记忆占优。宿主切根，不证明自主根演化或代码经济必要性。
- [B38c.1协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：转向真实执行反馈选择数据流结构候选，同一根在两种未知寄存器布局及无可行候选负对照中生成2个RewriteOp程序、按实际参考输出与隔离EXEC费选择严格更便宜的正确候选、CAS并重读登记执行不同输入。固定3轨迹、真实付费、独立账本、精确复演；不新增内核能力，仍为人为受限搜索，不宣称开放式演化或真实后续生产收益。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.1 验收及 B38c.2 伪改进反事实（冻结与实现）
- [CI #47597466091](https://github.com/iFrankStudio/OCEE/actions/runs/47597466091/job/145917717312) @1259410：c.1原生1/1 (4.84s)，3轨迹精确复演，b.1回归1/1 (13.84s)。[证据](./experiments/E001/evidence/B38c1-structural-search-native.txt)。同根f2a43ca，布局2/7实际42A旧执行、两候选27A，仅正确源分别18343cd/385d77a被CAS采用；布局0旧27A、两错误候选12A，保留旧。重新读登记并执行第二输入均正确。全费2523/2523/2503A、安装1125/1125/1130A、最终400A。只验证受限数据流搜索，不证明经济摊销或开放演化。
- [B38c.2协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：构造首样本静态摘要混叠三布局，单/双样本采用前验证六轨迹；双样本额外真实EXEC旧/候选，第三样本统一登记执行，单样本错误允许如实记录；原c.1回归。冻结同费先到规则、全部费及复演。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.2 验收及 B38c.3 费用剪枝与参考缓存（冻结与实现）
- [CI #47600637387](https://github.com/iFrankStudio/OCEE/actions/runs/47600637387/job/145927798923) @3df8624：c.2原生1/1 (12.65s)，6轨迹精确复演，c.1回归1/1 (5.27s)。[证据](./experiments/E001/evidence/B38c2-sample-alias-native.txt)。单样本布局8/9/10均采用首候选，第三样本false/true/false；双样本实际第二验证false,true / true,false / false,false，选择3ea32c3/43080da/保留旧，第三样本3/3正确。单/双全费2775/3387、2774/3387、2785/3345A；新增612/613/560A，最终均400A，错误在纯工具诊断中记录而非真实生产损失。有限样本及人为构造边界保留。
- [B38c.3协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：保持双样本采用要求，真实费用先行剪枝不可能胜出者，单次有界纯工具搜索中缓存实际第二旧参考；3新轨迹和c.2回归。独立核对真实旧参考次数、实际候选索引、采用及第三输入、全费用与复演。无内核改动，非自主优化，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.3 首轮未达验收及 B38c.3-r1 参数槽修复
- [CI #47601343347](https://github.com/iFrankStudio/OCEE/actions/runs/47601343347/job/145930029284) @13dda65：c.2回归1/1 (12.90s)，c.3测试框架1/1 (6.03s)但机制**未通过验收**。 [原始失败证据](./experiments/E001/evidence/B38c3-economic-search-first-failure.txt)。3轨迹均首候选实际正确且降费后InvalidCode，第二参考0次、无第二验证/采用/最终执行，精确复演；全费2248/2248/2259A，安装1455/1455/1460A，最终均400A。不可视作成功或节费证据。
- 根因检查：原缓存参数传播对所有边统一append 85，但反馈目标参数中85被插在已有Bytes反馈2之前。Yield反馈由VM追加，显式Branch/Jump已有反馈参数，append导致缓存与反馈同型互换；静态类型检查无法识别，运行解析空缓存为反馈导致InvalidCode（代码分析，待原生确认）。r1仅根据目标原始参数槽插入85，不改世界、候选、样本、比较、缓存内容或冻结预测。增加三轨迹全部记录后严格验收断言，避免测试框架通过被误读为机制通过。c.2回归、c.3三轨迹重跑；待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.3-r1 验收及 B38c.4 持久资源准入（冻结与实现）
- [CI #47602394988](https://github.com/iFrankStudio/OCEE/actions/runs/47602394988/job/145933343524) @c14ac49：c.3-r1原生严格1/1 (3.92s)，3轨迹精确复演，c.2回归1/1 (7.34s)。[证据](./experiments/E001/evidence/B38c3-r1-economic-search-native.txt)。真实参考各1次，二次候选索引[0,1]/[0]/[0,1]，选择及第三样本与c.2双样本一致；全费3309/3192/3272A，较3387/3387/3345省78/195/73A，安装1455/1455/1460A，最终均400A。首次失败已归档，参数槽修复有效，仍为人为优化。
- [B38c.4协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：在第二次校准读后实际到期，VM付费读取真实余额并以已赚收入推断持久额度；固定2200A准入门与无门同图对照，400/3000A真实支付×三布局×两臂12轨迹；不足延期保留旧，不救资。实际全费用及失败、精确复演，原c.3-r1回归。阈值由研究者设定、宿主暂停，非自发预算学习或净收益证明。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.4 首轮编译失败及 B38c.4-r1 类型标注修正
- [CI #47603154441](https://github.com/iFrankStudio/OCEE/actions/runs/47603154441/job/145935745031) @c4bc995：Rust E0282，b38_structural_search.rs:290，gate_balance 的 Option 类型在首次 unwrap().min(credit) 调用处未能推断；原生测试未执行，0条新轨迹、无回归结果。[编译失败证据](./experiments/E001/evidence/B38c4-earned-finance-first-failure.txt)。此为实验观察器编译问题，不是个体融资失败或成功。
- r1 仅显式标注 gate_balance:Option<u64>，不改 VM 图、资源规则、2200A门槛、价格、暂停边界、验收或旧实验。重新触发原c.3-r1回归和c.4完整12轨迹，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38c.4-r1 验收及 B38d.1 真实生产摊销（冻结与实现）
- [CI #47603443195](https://github.com/iFrankStudio/OCEE/actions/runs/47603443195/job/145936649712) @f6a10d5：c.4-r1原生严格1/1 (25.78s)，12轨迹精确复演，c.3-r1回归1/1 (6.31s)。[证据](./experiments/E001/evidence/B38c4-r1-earned-finance-native.txt)。第二校准读后真实到期，低/高准入实读367/2967A。低400无门Gas三条无候选、余83/83/91A；有门正常延期3/3、费67A、余333A。高3000无/有门均完整搜索、8/9采用、10保留、第三样本正确；后期费用1674/1557/1633 vs1680/1563/1639，最终1326/1443/1367 vs1320/1437/1361A。额外门费6A。首款后临时额度真实归零、无补资，搜索阶段自主收入承担；固定准入人为设定，宿主时序干预，非证明净收益。
- [B38d.1协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：将c.3真实结构搜索接入B32真实摘要生产路径；原24项开发夹具，3000首款+23×220=8060A承诺，真实step32后无临时额度，6轨迹比较搜索与沿用旧版本。全费/安装、每笔实际产物和付款、累计余额、候选/登记、复演；原c.4-r1回归。24项上限不足以证明长期回本；待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38d.1 经济假设失败及 B38d.2 廉价生产强基线（冻结与实现）
- [CI #47603838560](https://github.com/iFrankStudio/OCEE/actions/runs/47603838560/job/145937866070) @267090b：c.4-r1回归1/1 (28.06s)，d.1严格预测失败 (16.66s)。[证据](./experiments/E001/evidence/B38d1-paid-structural-amortization-first-failure.txt)。6轨迹均真实Gas精确复演；不搜索布局8/9/10付14/14/15项，搜索7/8/7项，后者真实采用8/9、10保留；最终9/9/30 vs4/0/8A。首款3000A后每项实际完整生产约407–429A、收入220A，负边际收益。准备生产前额外搜索1483/1366/1441A；不将单次EXEC节费视作可持续。原全完成预测被证伪；保持历史根及参数、原始失败归档，将旧测试验收改为已知负结果回归，明确不是确认原假设。
- [B38d.2协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：原收入和任务不变，布局8/10×精简旧工具/精简搜索/直接SHA256强基线，共6新轨迹。实际ReadBinary状态与报价、移除重复本地验证（买方仍独立核验）、直接计算绕过登记/EXEC；全部费用、真实付款与逐项余额，允许真实Gas而非假定成功。原d.1负结果回归，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38d.2 验收及 B38d.3 受保护前缀解析（冻结与实现）
- [CI #47604510631](https://github.com/iFrankStudio/OCEE/actions/runs/47604510631/job/145939957151) @eeefbe1：d.2原生1/1 (18.82s)，6轨迹精确复演；d.1负结果回归1/1 (13.89s)，非原d.1假设成功。[证据](./experiments/E001/evidence/B38d2-lean-paid-production-native.txt)。布局8/10精简旧工具23/24项、最终16/505A；搜索12/13项、10/1A；直接两布局24项、最终2717A，全费5493A（不含初安装）、第一款后每任务231–233A仍亏损。直接计算优于可执行工具修订；未实现正资源增长。
- [B38d.3协议](./experiments/E001/DEV-B38-POLICY-REVISION.md)：冻结原报价/任务/计费，直接计算根中检查实际合法报价task_id字段前缀及闭合引号，匹配则切取真实字节，否则通用解析；两条同环境正常/强制回退轨迹，真实输出/支付/全账、原d.2回归。非世界协议改动、非自主优化、不适用于任意恶意JSON。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B38d.3 验收、摘要链收束与 B39a.1 组合表示基准
- [CI #47605096098](https://github.com/iFrankStudio/OCEE/actions/runs/47605096098/job/145941786972) @0409ff4：d.3原生1/1 (4.21s)，两轨迹精确复演，d.2回归1/1 (14.19s)。[证据](./experiments/E001/evidence/B38d3-guarded-prefix-native.txt)。两臂24项，原直接费用5493A、最终2717A；前缀快路径5092A、最终3118A，首款后净+118A，后续稳定214A/项（首项216A），真实220A收入；强制回退5700A、最终2510A；两臂安装1855A。正增长仅首款后有限链，安装临时额度、研究者路径优化，不证明开放演化或完整自筹生命周期。单一原语摘要链不再作结构创新主线。
- [B39a.1 协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：继承S34/S36有限组合语法，三规则×代码专用图/四字节数据解释器，真实安装/加载/24次隔离EXEC、独立参考、全费用及精确复演；同等先验知识，不含学习/生产收入，宿主组装输入，明确是表示基准。原d.3回归，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39a.1 验收及 B39a.2 活动VM编译（冻结与实现）
- [CI #47605466967](https://github.com/iFrankStudio/OCEE/actions/runs/47605466967/job/145942943903) @8922a99：a.1原生1/1 (1.39s)，6轨迹精确复演，d.3回归1/1 (6.60s)。[证据](./experiments/E001/evidence/B39a1-composition-representation-native.txt)。解释器/专用三规则隔离24次1212/282、1404/330、1428/378A，总1566/313、1758/365、1782/416A。解释器5540B，专用328/387/439B；共享解释器一次安装，宿主生成专用图，不证明真实编译净收益。
- [B39a.2协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同样规则和共享解释器，活动VM实际读规则、RewriteOp三次/AppendInstructions、hash、付费版本/登记及重新读取，随后共同24次执行循环，数据臂VM付费拼接描述符。三规则×两臂6轨迹，独立输出/全账/复演，原a.1回归，非学习/持久收入，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39a.2 验收及 B39a.3 同知识获取后编译（冻结与实现）
- [CI #47608732822](https://github.com/iFrankStudio/OCEE/actions/runs/47608732822/job/145953260922) @0124907：a.2原生1/1 (4.54s)，6轨迹精确复演，a.1回归1/1 (1.32s)。[证据](./experiments/E001/evidence/B39a2-runtime-compilation-native.txt)。三规则实际生成/登记/再读，准备555/596/628 vs5A、完整运行2035/2124/2204 vs2632/2824/2848A，等安装944A，净节597/700/644A，调用前缀交叉13/12/13次。预置规则，无收入或学习。
- [B39a.3协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：从三条实际读取的标签而非预置规则出发，共享解释器真实逐候选EXEC，枚举54描述、首不一致淘汰、全部匹配才写/读规则，再编译或解释24次；6正轨迹+1无解负对照，真实全费和复演，原a.2回归。临时30000A/256tick覆盖学习，非持久融资、有限语法及研究者标签。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39a.3 验收及 B39a.4 需求条件化编译（冻结与实现）
- [CI #47609073999](https://github.com/iFrankStudio/OCEE/actions/runs/47609073999/job/145954330993) @9e1fa6d：a.3原生1/1 (16.78s)，7轨迹精确复演，a.2回归1/1 (4.15s)。[证据](./experiments/E001/evidence/B39a3-learn-then-compile-native.txt)。实际规则序号1/32/41，调用4/35/44，学习474/4402/5568A；解释3122/7242/8432 vs编译2526/6542/7790A，净节596/700/642A。负例54次拒绝6903A、无记忆/编译/后续调用。有限语法、可信标签、临时资源。
- [B39a.4协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：相同学习根，实际付费读取6/24需求，16固定准入门和固定解释/编译强对照，二次读取实际循环上界，动态调用拼接；12新轨迹，原a.3回归；全部费用及复演，均等混合权重仅实验假设。阈值人为选定，不是自主预测/融资，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39a.4 验收及 B39a.5 真实费用观察（冻结与实现）
- [CI #47609445408](https://github.com/iFrankStudio/OCEE/actions/runs/47609445408/job/145955506902) @7ab7844：a.4原生1/1 (31.42s)，12轨迹精确复演，a.3回归1/1 (19.21s)。[证据](./experiments/E001/evidence/B39a4-workload-choice-native.txt)。等权四环境全运行19232/18664/17990A，安装各6596A，16门节1242/674A。短解释长编译均正确完成；门人为冻结。
- [B39a.5协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：最后匹配学习EXEC实际gas_charged保存/加载，F及深度驱动人为成本模型T=ceil((550+40d)/(F-(6+2d)+8))；6/14/24需求、两规则、固定16/观察/固定14三臂18轨迹，计观察及安装费、真实选择/复演；原a.4回归。非自主完整成本学习，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39a.5 验收与负收益、B39b.1 共享特征学习（冻结与实现）
- [CI #47610451057](https://github.com/iFrankStudio/OCEE/actions/runs/47610451057/job/145958677972) @71202db：a.5原生1/1 (49.70s)，18轨迹精确复演，a.4回归1/1 (31.65s)。[证据](./experiments/E001/evidence/B39a5-measured-workload-native.txt)。实测39/48A均得14门，固定16/观察/固定14运行27200/27498/27102A、安装9894/10812/9894A，观察每轨迹多66运行+153安装，未改善决定；保留负结果。
- [B39b.1协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：针对474/4402/5568A学习费，三样例真实执行共享特征筛选器，每次返回54位匹配字节，VM交集选择后原解释器3次复验；同样预装/读写与24次解释，三正及无解×两臂8轨迹，原a.5回归。实际mask/账本/复演，非自主发明优化、非收入，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.1 验收及 B39b.2 混合学习（冻结与实现）
- [CI #47610862786](https://github.com/iFrankStudio/OCEE/actions/runs/47610862786/job/145960016874) @3911d53：b.1原生1/1 (19.47s)，8轨迹精确复演，a.5回归1/1 (41.00s)。[证据](./experiments/E001/evidence/B39b1-factored-learning-native.txt)。顺序/筛选三正学习475/2205、4403/2601、5569/2712A；无解6904/2505A；全运行3123/7243/8433/6904 vs4853/5441/5576/2505，安装2694/2690。浅层劣、复杂及无解优，非普适。 
- [B39b.2协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原3正规则+无解，固定顺序/筛选/混合三臂12轨迹；混合先真实试0..3，最后实际不匹配触发筛选，原独立验证及解释复用，完整费用及复演；原b.1回归。人为前缀预算、固定有限语法，无真实收入。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.2 验收及 B39b.3 前置探索预算消融
- [CI #47612730258](https://github.com/iFrankStudio/OCEE/actions/runs/47612730258/job/145965832602) @4629687：原生12轨迹精确复演，b.1回归通过。等权总费用含安装36479/29135/29144A（顺序/筛选/混合），混合较筛选多9A，保留负结果。[证据](./experiments/E001/evidence/B39b2-hybrid-learning-native.txt)。
- [B39b.3冻结协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：纯筛选/四候选/两候选混合三臂×原四环境，真实前缀失败后切换、原复验及24次解释不变，全费/精确复演，b.2回归。两候选是样本内人为消融，不是自主预算学习或外样本泛化。待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.3 验收及 B39b.4 跨夹具对照
- B39b.3 [CI #47613071182](https://github.com/iFrankStudio/OCEE/actions/runs/47613071182/job/145966910988) @ecefa78：原生1/1 (24.98s)，12轨迹精确复演，b.2回归1/1 (32.13s)。筛选/四候选/两候选总含安装29135/29144/28355A。新两候选浅/中/深/无解总5869/8429/8564/5493A，安装2737A不变；后三环境前置解释执行从4减至2，每环境节263A，浅层仍4次解释不切换。较筛选节780A，较四候选节789A；原四环境样本内优化。 [证据](./experiments/E001/evidence/B39b3-prefix-budget-native.txt)。
- [B39b.4协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原四根及阈值不动，七新目标+无解、三新标签、原24次执行，32轨迹及b.3回归；预先独立枚举语义，不预设经济胜负。非盲测、非自主学习预算，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.4 原生验收及 B39b.5 候选表达式共享
- B39b.4 [CI #47614311080](https://github.com/iFrankStudio/OCEE/actions/runs/47614311080/job/145970842369) @1d825ca：原生1/1 (71.57s)，32轨迹精确复演，b.3回归1/1 (21.26s)。顺序/筛选/四候选/两候选含安装总68691/60212/60111/58535A。两候选按冻结八环境5500/5869/7949/8045/8300/8711/8668/5493A，较纯筛选节1677A、较四候选节1576A；顺序仍在若干低序号任务便宜。原根hash保持，前两赢家不筛选，其余六环境真实前置失败后切换。样本内选门、非盲测跨夹具，不能证明通用优势。 [证据](./experiments/E001/evidence/B39b4-heldout-learning-native.txt)。
- [B39b.5协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原筛选/两候选 vs 共享表达式筛选/两候选，原八环境32轨迹，交换律复用及深度结果共享、54字节原序号及独立验证保持、全费及复演，b.4回归；研究者代数优化，非自主发现，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.5 原生验收及 B39b.6 空候选掩码早停
- B39b.5 [CI #47614694685](https://github.com/iFrankStudio/OCEE/actions/runs/47614694685/job/145972050651) @5e19ca8：原生1/1 (44.20s)，32轨迹精确复演，b.4回归1/1 (52.47s)。原筛选/原混合/共享筛选/共享混合含安装60212/58535/53732/53027A；共享筛选安装2366A、混合2413A，各较原少324A；完整筛选学习/运行每轨迹少486A，混合前两赢家不筛选故运行不变。共享混合八环境5176/5545/7139/7235/7490/7901/7858/4683A，较原混合少5508A，较共享筛选少705A。原根hash与54字节独立审计保持；研究者代数优化、非自主发现。 [证据](./experiments/E001/evidence/B39b5-shared-filter-native.txt)。
- [B39b.6协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：共享纯筛选/混合与对应空掩码早停，七正四负44轨迹，负例覆盖首次/第二/第三空掩码及各掩码非空联合无解；真实反馈及完整费用、复演，b.5回归。研究者预设早停规则，非自主学习，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.6 验收及 B39b.7 位图前缀交集
- B39b.6 [CI #47615110829](https://github.com/iFrankStudio/OCEE/actions/runs/47615110829/job/145973353355) @b9c4516：原生1/1 (67.18s)，44轨迹精确复演，b.5回归1/1 (59.95s)。共享筛选6/混合7/筛选早停8/混合早停9全成本66886/67463/64715/65250A；正例49347/48344/50075/49030A，负例17539/19119/14640/16220A。早停新增安装83A，四负例实际筛选1/2/3/3次，均拒绝不保存。纯早停较原纯筛选省2171A，原混合较原纯筛选贵577A；分布改变最优策略，不宣称普适优势。 [证据](./experiments/E001/evidence/B39b6-empty-mask-native.txt)。
- [B39b.7协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原两早停根与新两位图根，54位压缩为7字节、前两掩码交集空即拒绝、末次按原序号选首匹配及三次复验；原十一环境44轨迹、全费/精确复演、b.6回归。非自主创新，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39b.7 验收及 B39c.1 标签歧义反事实
- B39b.7 [CI #47615723252](https://github.com/iFrankStudio/OCEE/actions/runs/47615723252/job/145975296153) @2cc1efb：原生1/1 (52.31s)，44轨迹精确复演，b.6回归1/1 (49.75s)。原早停纯/混合与位图纯/混合全成本64715/65250/62239/63151A，位图安装增加178A；正例50075/49030/48544/47876A，负例14640/16220/13695/15275A。联合无解由3次筛选减至2次，其他负例1/2/3次保持；全部正例正确。最优位图纯筛选较原纯早停省2476A，非普适优势。 [证据](./experiments/E001/evidence/B39b7-packed-bitmap-native.txt)。
- [B39c.1协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原位图纯根与第四标签复验根、六环境12轨迹，前三单字节标签诱发三错误规则；两臂同读四标签，新增真实复验后拒绝不匹配、无替代搜索；原24后续输出错误数、全费及精确复演，b.7回归。宿主标签，非自主获取、修复或泛化证明，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.1 验收及 B39c.2 反例驱动候选修复
- B39c.1 [CI #47616836277](https://github.com/iFrankStudio/OCEE/actions/runs/47616836277/job/145978778540) @5b24491：原生1/1 (22.60s)，12轨迹精确复演，b.7回归1/1 (69.01s)。原三标签根在目标8/20/50误选4/19/0，分别持久化并产出24个错误结果，总72次；第四标签根真实复验后均正常拒绝，无持久化、无后续产出，其余0/4/32均24次正确。正确三环境验证额外总费200/209/214A，拒绝三环境总费4418/4431/4343A；不能以拒绝导致的少执行费用宣称经济优势。宿主提供第四标签，未修复知识。 [证据](./experiments/E001/evidence/B39c1-ambiguous-labels-native.txt)。
- [B39c.2协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原拒绝根与新有界修复根，六正一负14轨迹；第四标签实际不符后顺序搜索剩余候选并验证四标签，成功才保存，完整账本与精确复演，c.1回归。非自主获取标签或开放演化，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.2 验收及 B39c.3 四标签位图强对照
- B39c.2 [CI #47617137395](https://github.com/iFrankStudio/OCEE/actions/runs/47617137395/job/145979731146) @3b03738：原生1/1 (40.82s)，14轨迹精确复演，c.1回归1/1 (25.37s)。修复根真实反例触发4→8、19→20、0→50，验证18/8/74次，三环境各24正确产出，全费8542/7513/15744A；原拒绝根无产出。无解验证84次、14036A，正常拒绝。未触发修复三环境仅新增23A安装，均正确。六正环境全部完成，无错误持久化；有限语法内候选修复，非持久知识在线修复。 [证据](./experiments/E001/evidence/B39c2-counterexample-repair-native.txt)。
- [B39c.3协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原顺序修复根与四标签位图根，七环境14轨迹；第四真实筛选、位图交集、独立四标签复验，等产出全费、精确复演，c.2回归。全部标签预供，非自主获取或在线修正，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.3 验收及 B39c.4 晚到标签修正
- B39c.3 [CI #47617471753](https://github.com/iFrankStudio/OCEE/actions/runs/47617471753/job/145980779681) @fe2a7fd：原生1/1 (49.05s)，14轨迹精确复演，c.2回归1/1 (41.59s)。四标签位图六正例4筛选/4验证，各24正确产出，无解4筛选/0验证；顺序修复 vs 位图全费目标0/4/8/20/50/32/54分别6791/7322/8542/7513/15744/7331/14036A vs 7413/7944/7596/7700/8000/7954/4518A。原修复相同语义保持；位图在目标50省49.19%、无解省67.81%，简单任务更贵。所有四标签预供，仍未修正已保存知识。 [证据](./experiments/E001/evidence/B39c3-four-mask-native.txt)。
- [B39c.4协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：先真实三标签学习并保存v0，宿主随后付费CAS追加第四标签；同根同续体读取旧知识与真实复验，失配CAS为空v1，控制停止/新臂四标签重学后CAS v2；七环境14轨迹、版本与账本精确复演，c.3回归。尚无旧知识生产、主动取证、全局隔离或开放演化，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.4 验收及 B39c.5 已使用知识修正
- B39c.4 [CI #47618000048](https://github.com/iFrankStudio/OCEE/actions/runs/47618000048/job/145982448355) @0e2112b：原生1/1 (63.25s)，14轨迹精确复演，c.3回归1/1 (51.43s)。两臂先实际保存v0，宿主仅付费追加第四标签（9/11A）。一致目标0/4/32保留v0，各24正确产出，费用8360/8891/8904A；矛盾目标8/20/50停止臂CAS空v1，修复臂CAS v2且各24正确产出，费用10697/10814/11026A；无解两臂空v1，修复臂7545A。修复臂失配后总7筛选，成功7标签验证，另1次旧规则探测；同根同续体，账本及审计一致。首次已持久化规则的有限修正，未验证修正前的生产。 [证据](./experiments/E001/evidence/B39c4-persistent-revision-native.txt)。
- [B39c.5协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：旧v0真实读取并执行3次，第三次完成后宿主付费追加第四标签，复验后隔离/修复，再进行24次生产；七环境14轨迹，旧/新错误分别计数、版本/费用/精确复演、c.4回归。旧EXEC无真实收入，历史错误不撤销，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.5 首轮验证失败与修复
- B39c.5 首轮原生 @b420f2e [CI #47620956550](https://github.com/iFrankStudio/OCEE/actions/runs/47620956550/job/145991676237)：c.4回归1/1 (41.11s)，14轨迹及原根hash/费用保持；c.5在根validate阶段 InvalidProgram("block count")，未产生新轨迹，保留[失败证据](./experiments/E001/evidence/B39c5-used-knowledge-block-limit-failure.txt)。修复：仅used=true的两阶段根，将固定false的rule_load→interpret、sample→prefix分支静态化，沿既有可达性裁剪去除未启用编译路径；原c.4构造不动，不放宽128块限制，不改任务、预算、审计或验收预期，新增实际块数日志。重跑原两测试；新能力尚未验收。
- G0 GO/G1,G2 NO-GO；暂不进入后续实验，待c.5原生验收。

### 2026-12-06 — B39c.5 验收及 B39c.6 修复期间资源耗尽
- B39c.5 [CI #47621384764](https://github.com/iFrankStudio/OCEE/actions/runs/47621384764/job/145993026577) @ea2fc43：裁剪未启用编译路径后两根124块（原128上限不变），原生1/1 (41.94s)，14轨迹精确复演，c.4回归1/1 (40.69s)。目标8/20/50在两臂分别各产生3个旧错误输出；修复臂隔离v1后修正v2、各24正确输出，全费10900/11019/11203A；停止臂保留空v1、无后续输出。目标0/4/32保留v0、旧3及新24均正确；无解维持v1，修复臂7722A。历史错误不可撤销，实际隔离EXEC非经济结算。首轮失败证据保持。 [证据](./experiments/E001/evidence/B39c5-used-knowledge-native.txt)。
- [B39c.6协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原修复根，四矛盾环境×6500/7000A预算8轨迹，检验隔离v1后重学Gas停止、不发布v2、不继续生产；原14轨迹回归，真实账本与精确复演。预算据前轮选定，非盲测；不证明恢复或普适安全，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.6 验收及 B39c.7 周期补给恢复
- B39c.6 [CI #47621925980](https://github.com/iFrankStudio/OCEE/actions/runs/47621925980/job/145994720846) @6376f02：原生1/1 (21.60s)，8轨迹精确复演，c.5回归1/1 (63.76s)。原修复根927bbfc不变，6500A四环境均完成初始3筛选而重学0次，余额0/0/1/0A；7000A均完成重学2次，余额1/2/0/0A。全部Gas停止时CAS空v1、无v2、无新产出，旧3产出历史保留。仅验证选定预算的首次耗尽截面，不证明自动恢复。 [证据](./experiments/E001/evidence/B39c6-revision-budget-native.txt)。
- [B39c.7协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同根、四环境×双预算8轨迹，Gas后宿主仅NOOP推进至epoch边界，自然补给后原续体继续，区分VM耗尽与world action失败反馈；空v1/正确v2、后续产出、跨epoch账本与精确复演，c.6回归。非自主等待或赚钱，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.7 验收及 B39c.8 Gas反馈重试
- B39c.7 [CI #47640101465](https://github.com/iFrankStudio/OCEE/actions/runs/47640101465/job/146052297051) @0389c87：原生1/1 (47.22s)，8轨迹精确复演，c.6回归1/1 (12.36s)。6500A四环境均世界调用Gas，第二周期消费失败反馈后正常拒绝，空v1；7000A目标8/20为VM片耗尽，重学已完成2筛选、补给后继续剩余2筛选及4复验、CAS v2、24正确产出，全费10900/11020A；目标50/54为世界调用Gas，保持空v1并拒绝。六世界调用失败均无重试，补给本身不足以恢复。等待由宿主NOOP调度，非自主等待。 [证据](./experiments/E001/evidence/B39c7-epoch-resume-native.txt)。
- [B39c.8协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：仅重学四只读筛选真实Gas反馈可单次重试，保留成功掩码、非Gas与写入错误不重试；裁剪未用顺序路径保持块上限。四矛盾环境×双预算8新增轨迹，c.7回归，宿主NOOP至自然epoch补给、原完整账本与精确复演。根成本可能改变耗尽点，失败保留，非自主等待或赚钱，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.8 验收及 B39c.9 连续调度
- B39c.8 [CI #47641558348](https://github.com/iFrankStudio/OCEE/actions/runs/47641558348/job/146056867339) @741685c：原生1/1 (99.08s)，8轨迹精确复演，c.7回归1/1 (81.22s)。新根befb43a共128块，6500A正例8/20/50均世界调用Gas后成功修复，费用11140/11245/11544A；7000A正例8/20世界调用Gas、50 VM耗尽，均成功，费用11263/11370/11302A。六正例均CAS v2、各24正确产出；两个无解环境空v1、全7筛选、无新产出（8062/7821A）。原根2/6可修复任务成功，新根6/6；安装差异改变耗尽点，仍依赖宿主NOOP暂停调度。 [证据](./experiments/E001/evidence/B39c8-gas-retry-native.txt)。
- [B39c.9协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原128块重试根、四矛盾环境×双预算8新增轨迹，去除Gas后的宿主NOOP暂停，连续自主tick，正常epoch补给；核验重复失败、费用、知识版本、正确产出和精确复演，c.8回归。允许正例拒绝，不假设成功；非自主资源获取，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39c.9 验收及 B39d.1 证据辨识力
- B39c.9 [CI #47642117721](https://github.com/iFrankStudio/OCEE/actions/runs/47642117721/job/146058631228) @c15f81e：原生1/1 (145.17s)，8轨迹精确复演，c.8回归1/1 (58.08s)。连续自主tick，无宿主NOOP；六正例均CAS v2各24正确产出，两无解空v1；枯竭期额外A费用全0，全部费用及余额与c.8一致。正常VM约束保留续体，非主动休眠或自主获能。[证据](./experiments/E001/evidence/B39c9-continuous-schedule-native.txt)。
- [B39d.1协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：原四标签根，六正环境×第四输入[4]/[21,3]共12轨迹，真实等数量标签；弱证据预期未缩小交集并在3环境产生各24错误输出，强证据正确；实际掩码、复验、产出及费用、精确复演，c.9回归。负证据为主动取证研究前置，不宣称已自主取证。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.1 验收及 B39d.2 预测分歧取证
- B39d.1 [CI #47646218857](https://github.com/iFrankStudio/OCEE/actions/runs/47646218857/job/146071659906) @aee8422：原生1/1 (32.11s)，12轨迹精确复演，c.9回归1/1 (210.23s)。弱第四输入[4]不缩小候选交集，六环境均通过四标签复验并持久化；目标8/20/50分别选4/19/0，各24错误输出，合计72错/72对。强第四输入[21,3]六环境均24正确输出，共144对；目标32两组均保留等价候选32/34。弱/强总费依目标0/4/8/20/50/32分别7411/7941/7941/7848/7411/7944A与7413/7944/7596/7700/8000/7954A。真实标签数、根、验证次数相同；证据质量造成差异，非个体主动取证。 [证据](./experiments/E001/evidence/B39d1-evidence-quality-native.txt)。
- [B39d.2协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：六正环境×正反无标签菜单×固定首项/分歧选择24轨迹；真实三掩码、付费候选预测分歧、实际请求后宿主CAS追加所选真实标签、四标签独立复验及生产；全费/精确复演，d.1回归。菜单含已知强输入、非原生oracle、自主生成问题或开放演化，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.2 验收及 B39d.3 数据生成取证
- B39d.2 [CI #47647499260](https://github.com/iFrankStudio/OCEE/actions/runs/47647499260/job/146075695924) @ac3cb51：原生1/1 (69.81s)，24轨迹精确复演，d.1回归1/1 (24.74s)。固定首项12轨迹216/288正确；主动分歧12轨迹288/288正确。目标0/4/8/20/50两菜单顺序都选[21,3]，32两候选等价、分歧0、选首项。固定臂全费7947–8536A，主动臂10744–11332A，强输入同产出对比新增约2796A（含安装、预测、选择）。均真实请求后付费宿主追加标签；菜单含已知强输入、非自主生成。 [证据](./experiments/E001/evidence/B39d2-query-choice-native.txt)。
- [B39d.3协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：六正环境×原逆标签顺序×复用x0/分歧选择/直接拼接三臂36轨迹；无外部菜单，VM生成x0||x1，真实请求后宿主CAS追加标签；全费及精确复演，d.2回归。直接拼接为强廉价对照；生成操作预设、非盲测，非开放演化，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.3 验收及 B39d.4 拼接方向边界
- B39d.3 [CI #47649510998](https://github.com/iFrankStudio/OCEE/actions/runs/47649510998/job/146082095822) @f9e30a8：原生1/1 (147.54s)，36轨迹精确复演，d.2回归通过。复用x0臂144/288正确；分歧生成与直接拼接各288/288正确；相同生成输入的10条配对轨迹分歧臂各多2796A，目标32两顺序直接拼接亦正确（分歧为0），成本差2796/2786A。直接拼接全费7887–8475A，分歧臂10683–11271A。原实验无外部菜单，研究者规定拼接方式；负面成本效益结论仅适用该矩阵。 [证据](./experiments/E001/evidence/B39d3-generated-query-native.txt)。
- [B39d.4协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：六反例目标×初始输入互换×固定正拼/分歧/固定反拼36轨迹；VM自生成两方向，实际付费取证、四标签复验及生产，d.3回归。预枚举边界非盲测，不外推净收益或普适正确率。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.4 验收及 B39d.5 取证成本
- B39d.4 [CI #47651761256](https://github.com/iFrankStudio/OCEE/actions/runs/47651761256/job/146089182975) @f39aa3d：原生1/1 (126.37s)，36轨迹精确复演，d.3回归1/1 (126.48s)。固定正/反拼接各144/288正确、全费均98849A；分歧臂288/288正确、全费132026A（+33.56%）。全部六目标的两种初始顺序均选择[0,1]，排除了固定方向策略；本矩阵有意选边界，不能外推总体收益。 [证据](./experiments/E001/evidence/B39d4-query-order-native.txt)。
- [B39d.5协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同六目标×双顺序×预测合并/合并加短路两臂24新增轨迹，d.4回归。真实分歧位图与独立全候选参考一致，预计24/18预测调用，产出/全费/精确复演，费用优势不预设。研究者设计而非自主优化，待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.5 验收及 B39d.6 位图成员判定
- B39d.5 [CI #47654404123](https://github.com/iFrankStudio/OCEE/actions/runs/47654404123/job/146097411540) @999cc7a：原生1/1 (71.65s)，24轨迹精确复演，d.4回归1/1 (96.62s)。原分歧全费132026A，合并臂127970A，合并短路臂124814A（降5.46%）；安装合计54588/55068A，预测调用24/18，均288/288正确、选相同输入。首项无分歧时短路臂额外59A，首项非零时节约585/586A；成本优势依赖输入顺序分布。 [证据](./experiments/E001/evidence/B39d5-query-cost-native.txt)。
- [B39d.6协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同六目标×双顺序×完整/短路两臂24新增轨迹，d.5回归；按组位图AND判断活跃成员，保持精确分歧值、请求和产出，验证全费与复演。费用优势不预设，研究者设计，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-06 — B39d.6 验收及 B39d.7 残余不确定性
- B39d.6 [CI #47660065457](https://github.com/iFrankStudio/OCEE/actions/runs/47660065457/job/146115327850) @9dc9739：原生1/1 (67.60s)，24轨迹精确复演，d.5回归1/1 (68.46s)。完整/短路两臂全费125666/122792A，安装合计53412/53892A；相对d.5同臂分别降2304/2022A，预测调用24/18、分歧位图、所选输入均保持，均288/288正确。最佳臂相对d.4降6.99%，本次边际降1.62%。暂止代数微优化，转向残余不确定性。 [证据](./experiments/E001/evidence/B39d6-query-bitmap-native.txt)。
- [B39d.7协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：六目标×候选顺序互换×完整分歧/固定第二项/短路三臂36轨迹；生成两种均非零分歧输入，独立参考最坏残余桶4/2，预期原选择策略仍错，验证真实请求/四标签/生产/全费及精确复演，d.6回归。宿主分桶不提供个体，非盲测，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39d.7 验收及 B39d.8 最坏分区
- B39d.7 [CI #47663167652](https://github.com/iFrankStudio/OCEE/actions/runs/47663167652/job/146125094840) @69f4562：原生1/1 (131.93s)，36轨迹精确复演，d.6回归1/1 (93.59s)。完整分歧/固定第二项/短路三臂各144/288正确，累计全费125673/98493/119205A，真实预测调用24/0/12。两个候选均非零分歧，弱候选残余4序号、强候选2序号；首项非零策略仍然通过四标签复验却错，确认信息是否有用与有多少用不可混同。 [证据](./experiments/E001/evidence/B39d7-partition-boundary-native.txt)。
- [B39d.8协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同六目标×双顺序12新增轨迹，真实VM预测直方图返回最大残余桶，两次付费评估后选较小者，d.7回归。独立参考核对真实请求/标签/复验/产出/全费/复演；非空<=255字节、语法序号非语义等价、非盲测，成本不预设，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39d.8 验收及 B39d.9 等价类分区
- B39d.8 [CI #47728442171](https://github.com/iFrankStudio/OCEE/actions/runs/47728442171/job/146332010078) @660f4b1：原生1/1 (43.84s)，12轨迹精确复演，d.7回归1/1 (131.26s)。实际24次最大桶评估均匹配独立参考，六目标双顺序均取[2,1,0]，8序号缩为2序号，288/288正确，全费144196A，安装46776A，相比原完整分歧125673A增14.74%。剩余2序号为交换律等价对；不证明普遍正确性。 [证据](./experiments/E001/evidence/B39d8-minimax-query-native.txt)。
- [B39d.9协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：同六目标×双顺序12轨迹，54序号归并29代数代表，真实精确掩码交集预计算，按活跃代表计数，独立参考核验最大桶2/1、请求、四标签复验、产出/全费/复演，d.8回归。未发现所试样本排名逆转，非完备语义等价或自主发现，待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39d.9 验收及 B39e.1 充分性门控
- B39d.9 [CI #47738243392](https://github.com/iFrankStudio/OCEE/actions/runs/47738243392/job/146363231535) @afaa651：原生1/1 (29.48s)，12轨迹精确复演，d.8回归1/1 (29.12s)。每个初始8序号对应4代数代表，最大桶4/2对应2/1，六目标双顺序均选[2,1,0]，288/288正确，累计全费135268A（较144196A降6.19%），安装48768A。代数归并与预交集共同改变成本，非自主发现。 [证据](./experiments/E001/evidence/B39d9-canonical-query-native.txt)。
- [B39e.1协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：六充分+六不充分环境×双顺序×固定取证/充分性门控双臂48新增轨迹；真实三掩码代表数1则停止请求并独立复验三标签，多个沿原取证，产出/全费/复演，d.9回归。充分仅限固定语法、真实标签与已知等价，非普适知识确定性；待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.1 验收及 B39e.2 发布门控
- B39e.1 [CI #47743230563](https://github.com/iFrankStudio/OCEE/actions/runs/47743230563/job/146379053703) @c53d475：原生1/1 (147.78s)，48轨迹精确复演，d.9回归1/1 (34.09s)。固定/门控两臂各576/576正确。充分12环境全费132998/111678A，降16.03%；不充分12环境135268/147244A，增8.85%；合计268266/258922A，降3.48%。门控省12请求、24预测、12筛选、12复验；安装成本上升。成本收益依赖环境混合比例，非普适充分性。 [证据](./experiments/E001/evidence/B39e1-evidence-sufficiency-native.txt)。
- [B39e.2协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：2充分+2取证后充分+8残余不确定环境×双顺序×旧门控/发布门控双臂48轨迹；真实四掩码代表数不为1拒绝发布及生产；覆盖率、错误产出、拒绝、全费、复演，e.1回归。拒绝不算正确产出，非盲测，不宣称全局无解或多轮取证。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.2 验收及 B39e.3 条件式取证扩展
- B39e.2 [CI #47751825638](https://github.com/iFrankStudio/OCEE/actions/runs/47751825638/job/146406184616) @db81d25：原生1/1 (202.67s)，48轨迹精确复演，e.1回归1/1 (228.08s)。旧/发布门控各24环境，旧臂192正确、384错误、全覆盖；门控192正确、0错误、384未产出（16拒绝，覆盖33.33%）；全费277988/241380A，拒绝节省错误生产费用不能当生产效率提升。充分4环境37054/38326A，取证可充分4环境48649/50489A，残余16环境192285/152565A。 [证据](./experiments/E001/evidence/B39e2-release-gate-native.txt)。
- [B39e.3协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：14环境×双顺序×发布门控/候选扩展56轨迹，原最佳桶非1才生成首字节翻位候选并实际付费评估，严格改善才采用；两负对照仍拒绝，核验覆盖率、正确产出、资源、复演，e.2回归。仅一次真实新标签，预设变换而非自主发现；待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.3 验收及 B39e.4 两轮取证
- B39e.3 [CI #47755210698](https://github.com/iFrankStudio/OCEE/actions/runs/47755210698/job/146416878524) @038be43：原生1/1 (237.89s)，56轨迹精确复演，e.2回归1/1 (202.40s)。原/扩展门控各28环境，192/576正确，0错误，20/4拒绝，覆盖28.57%/85.71%；全费279035/356826A，恢复产出伴随额外成本；原停滞16环境全部恢复，负对照4仍拒绝。扩展算子由研究者定义，仍仅一次真实新增标签。 [证据](./experiments/E001/evidence/B39e3-query-expansion-native.txt)。
- [B39e.4协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：6可两轮充分+2负对照×双顺序×单轮/两轮32轨迹；首次真实标签后以更新掩码再评估翻位候选，保证单一类才第二请求、CAS追加第五真实标签、再次门控及五次独立复验，24生产、全费、精确复演，e.3回归。有限预设路径、非盲测，不放宽世界资源/块数限制。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.4.1 工程修复
- B39e.4 原生 e.3 回归通过、16单轮对照精确复演；两轮根因块数超过128在构造校验失败，尚无两轮证据。[失败日志](./experiments/E001/evidence/B39e4-sequential-evidence-block-limit.txt)。
- 共享候选扫描和最多5次独立解释复验，显式3/4/5标签数，删除不可达复制块，保留原实验矩阵和全部世界约束。新根三/四标签分支未单独验收。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.4.2 工程修复
- e.4.1 原生e.3回归及16单轮对照通过；新根越过128块检查但参数数量校验失败，尚无两轮证据。[日志](./experiments/E001/evidence/B39e4.1-shared-verification-arity.txt)。
- 清除factored常量分支的旧顺序入口，加入逐边参数数量诊断；不改变VM、冻结矩阵或资源限制，CI先验新矩阵后回归。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.4.2 验收与 e.4.3 补验
- B39e.4.2 [CI #47764470475](https://github.com/iFrankStudio/OCEE/actions/runs/47764470475/job/146446330417) @4e38e92：原生1/1 (85.79s)，32轨迹精确复演，e.3回归1/1 (155.19s)。旧单轮16轨迹全拒绝、0产出，全费173841A；新两轮根93块（旧104），12轨迹两次真实请求、60筛选、60解释复验、288/288正确，全费191478A；4负对照第二评估后不请求且拒绝，全费47331A；新臂总238809A、覆盖75%。新根bf64b2987f6947edf2cd14abf781b9f8ab6065930b290366ce963d62956cad20。固定语法、预设有限第二轮算子、宿主可信响应，非自主算法发现。 [证据](./experiments/E001/evidence/B39e4.2-sequential-evidence-native.txt)。
- [B39e.4.3协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：e.3单轮根/e.4.2两轮根，6初始充分、2拼接充分、4翻位充分×双顺序×双臂48轨迹，验证实际3/4标签复验与不发多余第二请求，e.4.2回归；未更改学习算法或世界限制。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.4.3 验收及 B39e.5 候选扩展
- B39e.4.3 [CI #47768505776](https://github.com/iFrankStudio/OCEE/actions/runs/47768505776/job/146459112832) @54c777f: 原生1/1 (170.77s)，48轨迹精确复演，e.4.2回归1/1 (78.03s)，32轨迹精确复演。旧/共享根各576/576正确、0错；三标签12轨迹全费117390/118158A，拼接四标签4轨迹51133/51405A，翻位四标签8轨迹111453/111997A，合计279976/281560A（+0.57%）。各臂84筛选、84独立解释复验、12请求、32预测，均无第二请求。共享根93块，保留原预算与限制。仅为工程验收，非自主算法发现。 [证据](./experiments/E001/evidence/B39e4.3-shared-path-native.txt)。
- [B39e.5协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：B39e.5 冻结：对e.4.2原四个负轨迹（目标2/50×第二三标签交换），独立有限域预枚举长度1–3、字节0–7共584输入；每环境的2代数类中504输入最坏桶1、80输入桶2，所有8种单字节输入均桶2。说明原翻位失败为候选生成范围不足，不是语法内无解。沿用两轮93块根作为对照，新根仅在第二轮原首字节翻位评估不为1时，从已取得的第四标签输入复制字节串，翻转末字节最低位，再做一次付费分区评估，返回1才允许第二请求，否则拒绝。原正例6目标×双顺序保留作兼容对照；新旧两根各16轨迹共32，原e.4.3共享路径回归。独立计算每次真实掩码、分区、请求与标签CAS、五次复验、24产出、全费、精确复演；预计4旧负轨迹仍拒绝，新根4轨迹恢复，正例不多评估；不预设成本优势。保持30000A/256tick、128块及现有VM世界约束。末字节变换为研究者预置，非自主发现，不是通用最优取证或开放式演化。待原生，G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.5 验收及 B39e.6 有界生成循环
- B39e.5 [CI #47783329365](https://github.com/iFrankStudio/OCEE/actions/runs/47783329365/job/146507331473) @9f307b2：原生1/1 (189.56s)，32轨迹精确复演；e.4.3回归1/1 (244.86s) 48轨迹、e.4.2回归1/1 (113.29s) 32轨迹。旧两轮根12生产、4拒绝，288正确/0错，238809A；新根96块16生产、384正确/0错，261109A。原12正例仅安装额外1476A，预测48/请求24保持；4恢复轨迹5预测、2请求、5筛选、5解释复验、各24正确，合计68155A（旧拒绝47331A），实际第二请求[1,1]或[1,0,1]。新根9e0f4915099fa77d810243590878cc7c423578da11fb46e9f2b978e7ac02e1ce。未测试其他失败边界，非自主发现变换。 [证据](./experiments/E001/evidence/B39e5-residual-expansion-native.txt)。
- [B39e.6协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：B39e.6 冻结：停止逐个追加特例，检验VM有界生成-评价循环。沿用e.5根，只有第二轮首字节与末字节变换均未保证单类时，进入最多8次 RepeatBounded 循环；由计数器k=0..7构造[0,k]（非外部菜单），使用真实更新掩码逐项付费计算最大桶，首个桶1才请求第五标签，耗尽则拒绝；禁止宿主代选。新增三组初始样本、各两个目标、第二三样本双顺序、旧/生成根双臂24轨迹：A=[3,0],[1],[3]目标2/47，第一查询两拼接并列最小桶2，预计[0,0]一次成功；B=[0,0],[0],[1,0]目标1/10，选[0,0,1,0]后预计[0,0],[0,1]失败、[0,2]第三次成功；C=[0,0],[0],[2]目标2/11，选[0,0,2]后残余2代表对所有[0,k]同预测，八次耗尽，无第二请求且不发布。旧根12拒绝，生成根8生产192正确、4拒绝，0错误；预先枚举开发边界，非盲测、非全域无解。独立核验真实每次分区/请求绑定/CAS/复验/资源/完整复演，沿用30000A/256tick和128块上限，e.5原矩阵回归。额外预算成本不预设，生成语法与枚举上限为研究者先验，并非自主发明生成算法。附独立域诊断：在29既有代数代表、长度1–3字节0–7的584个输入中，406对代表均可区分；贪心选[6,1,0]、[4]即可形成全域签名区分（仅宿主诊断，不注入VM）。G0 GO/G1,G2 NO-GO，待原生。

### 2026-12-07 — B39e.6 验收及 B39e.7 双轴生成
- B39e.6 [CI #47804814001](https://github.com/iFrankStudio/OCEE/actions/runs/47804814001/job/146579884281) @da1f0f3：原生1/1 (114.46s)，24轨迹精确复演；e.5回归1/1 (222.02s) 32轨迹。旧根12拒绝、0产出、159854A；生成根102块，8生产192正确、0错、4拒绝、245510A。A/B/C各4轨迹全费旧53314/53270/53270A、新73854/82634/89022A；实际分区调用6/8/13次每轨迹，其中生成1/3/8次；A请求[0,0]、B请求[0,2]，C无第二请求及无发布。新根efd9258f839f149f183a06373da0d4727638ddd20ecf4e76c546dd7fcf43a81c。有限生成空间与算力耗费是实测瓶颈，不是全域无解。 [证据](./experiments/E001/evidence/B39e6-bounded-probe-native.txt)。
- [B39e.7协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：B39e.7 冻结：不增加8次生成评估上限、不添加特定环境分支。改变计数器到输入的通用映射：偶数k生成[k/2,0]、奇数k生成[0,(k+1)/2]，覆盖两字节的两个坐标轴，仍由同一活动VM生成、付费评价、首个单类保证才发第二请求。独立枚举29代表的406无序对：旧[0,k] k=0..7有23对不可分，交错双轴8输入可分全部406对；此结论仅在固定语法且残余恰为两代数类时保证存在单个区分输入，不保证多类一次可分，不是开放语义域证明。沿用e.6三组×双目标×双顺序，旧单轴/双轴双臂24轨迹；预期A首项[0,0]不变，B第四项[0,2]（多一次），C第五项[2,0]恢复，旧8生产192正确、新12生产288正确，无错误；核对真实输入、掩码、分区、版本化请求、五次复验、24产出、全费、精确复演。30000A/256tick及128块不变；旧e.6全矩阵回归。交错规则仍为研究者给定，非自主发现；不预设净收益，保留失败。G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.7 验收及 B39e.8 经验迁移
- B39e.7 [CI #47846920943](https://github.com/iFrankStudio/OCEE/actions/runs/47846920943/job/146725043190) @fa94fd7：原生1/1 (190.21s)，24轨迹精确复演；e.6回归1/1 (115.86s) 24轨迹。单轴/双轴各12环境，8/12生产、192/288正确、0错，累计245510/251914A，分区108/100次，双根均102块。A/B/C各4轨迹旧73854/82634/89022A、新73902/87106/90906A；新生成1/4/5次，C全部恢复。原生独立参考406对、单轴23盲对、双轴0盲对。新根8292a453d1f21296527b09882f5dd13f66e301e56a2ab7189a3362900ab59fd5。固定语法、两类残余的生成覆盖，不宣称开放语义域或自主发明。 [证据](./experiments/E001/evidence/B39e7-axis-generation-native.txt)。
- [B39e.8协议](./experiments/E001/DEV-B39-COMPOSITION-REPRESENTATION.md)：B39e.8 冻结：由人工调整生成空间转为经验因果迁移。三个供体按e.7双轴根执行A/B/C各首目标2/1/2、原顺序，真实五标签复验和24正确产出后提取实际第二请求字节（预期[0,0]/[0,2]/[2,0]）；不传标签、规则、掩码或目标序号。三个受体用同组另一个目标47/10/11及反顺序，分别接受每个供体的实际请求数据，构成3×3完全交叉9轨迹，加3供体共12。受体同一根、实际付费读取私有经验对象，将双轴候选循环旋转到历史输入对应索引0/3/4；保持8次上限、当前残余掩码实评、首个桶1才发请求、正常复验与发布，不信任旧经验为新答案。预枚举受体A/B/C×供体A/B/C的生成次数为[1,1,2]/[4,1,1]/[5,2,1]；匹配对角合计3次，A供体为零偏移控制合计10次，错配可有损益，不能假定总资源净收益。三供体和9受体各24正确、0错；实际计费、存储安装、读、旋转顺序、请求绑定、CAS、复验与精确复演。30000A/256tick、128块限制不变；e.7原矩阵回归。供受体为独立世界，宿主仅搬运真实经验字节并付费安装，不是同个体跨任务自主留存、自主挑选记忆或自行改写策略；该实验为后续原生持续记忆前置因果试验。G0 GO/G1,G2 NO-GO，待原生。

### 2026-12-07 — B39e.8.1 程序表示容量修复
- B39e.8.1 工程修复：原CI #47856230913 @ed7927c 三供体72正确、62817A、精确复演，受体根在构造校验因64KiB程序大小限制失败，未执行9受体及e.7回归。[失败证据](./experiments/E001/evidence/B39e8-history-program-size-failure.txt)。在受体根构造结束后将块标识及所有控制流边统一重命名为紧凑b0..bN，保留块顺序、全部指令、参数、分支、循环上限、外部调用、历史数据及冻结矩阵；记录压缩前后实际canonical bytes，仍由原VM校验。该修改改变根hash及安装费用，且仅是表示优化，不能视为自主改写；待原生。G0 GO/G1,G2 NO-GO。

### 2026-12-07 — B39e.8 补充诊断：强静态顺序基线（非原生验收）
- e.8.1 CI #47857350089 尚未验收。独立枚举e.7同8候选与29代表的406对，8种循环起点总预测次数537/459/459/512/487/441/435/536，最佳固定起点6；穷举全部40320排列最优434次（均匀代表对平均1.069次），先[3,0]覆盖378对，再[0,1]覆盖余28对；原顺序537次。三个已知实验残余对A/B/C原顺序1/4/5次、最优全域静态顺序2/1/1次，而匹配历史预期1/1/1次。因此相对零偏移的70%生成次数减少不能直接解释为超越强静态策略；同一矩阵上强基线差距仅1次，且经验获取/维护收费可能吞掉收益。此为固定语法、均匀两类残余参考，不代表真实环境分布，非盲测且不改变e.8冻结协议。后续自主留存实验须增加强固定顺序对照，分别报告获取、读写、重评与产出全费。 [可复算参考](./experiments/E001/evidence/B39e8-static-order-reference.py)。

### B39e.9a — 强静态基线原生补验
B39e.9a 冻结（强静态基线原生补验，独立于e.8.1回归状态）：沿用e.7双轴8候选，静态排列索引[6,1,0,2,3,4,5,7]只改变生成顺序，候选通过VM常量字节排列和当前计数器寻址，非宿主供给菜单或标签。原双轴顺序与强固定排列两臂，同A/B/C×双目标×双顺序24轨迹；预计每轨迹生成调用1/4/5对2/1/1，总40对16，均288正确/臂、0错。真实评估输入、掩码、请求、五次解释复验、24产出、安装费用、全费、精确复演；30000A/256tick、128块/64KiB保持。后续与e.8匹配受体同目标同顺序对比，不预设费用优势。强基线由固定语法完整枚举设计，非盲测；不是自主经验留存，不能将研究者设计的最优顺序算作个体学习。e.8.1待完整归档；不改其冻结矩阵。

### B39e.8.1 原生验收（补记）
B39e.8.1 [CI #47857350089](https://github.com/iFrankStudio/OCEE/actions/runs/47857350089/job/146761790675) @67594b6：经验迁移原生1/1 (106.58s) 12轨迹精确复演；e.7回归1/1 (186.96s) 24轨迹。受体108块，canonical bytes 67546→64750，未放宽64KiB；根d2bbc0732abd4b4291fde9a48e3658a49e2bab68b2f91c20748e58196e66bc10。三供体72正确62817A，9受体216正确、0错、176590A；生成次数矩阵[1,1,2]/[4,1,1]/[5,2,1]，全费矩阵[18652,18654,19755]/[21827,18529,18531]/[22780,19482,18380]A。匹配对角3次55561A、零偏移列10次63259A，减少7698A（12.17%，同受体根，含安装及历史读取）；供体获取成本未计入该差值，未与强固定策略原生比较。错配可能有益或有害；独立世界宿主搬运经验，不是自主持续留存。 [证据](./experiments/E001/evidence/B39e8.1-history-transfer-native.txt)。B39e.9a强静态基线已实现，待原生。G0 GO/G1,G2 NO-GO。

### B39e.9a 原生验收（同步补记）
CI #47858601221 @f9b5ffe 静态对照24轨迹、经验回归12轨迹通过；总费251914/225702A，均288正确/臂。匹配历史55561A vs 强静态56589A（-1.82%），未计供体62817A。详见DEV-B39协议。

### B39e.9b — 同世界经验留存与错配（冻结）
B39e.9b 冻结：同世界同actor同根双任务持久化前置实验。两臂均从强静态根派生，仅经验臂在生成阶段付费ReadBinary私有历史对象（初始化为空，两臂同等），历史[0,1]则交换强静态候选序列首对（其余按相邻对交换，8项仍无重复）；其他值冷启动原静态顺序。仅五标签独立解释复验通过后，实际写入第五样本的输入为经验；历史不含标签、规则或目标标识。后续任务不搬运/注入历史，宿主只在正常epoch边界通过付费CAS更新真实三标签和重新激活同hash根；任务首样本附显式CAS期望版本元数据（仅对象生命周期字段，不能用于选规则）。两个预枚举新目标序列×两臂，共4持续轨迹、8任务：共同首任务目标19样本[4],[0],[0,0]；稳定次任务目标28样本[4],[0,0],[0]，残余不同但两者均需[0,1]；切换次任务目标38样本[0,0],[2],[0]，需要[3,0]。静态生成次数稳定2→2、切换2→1；经验臂2→1、2→2，经验正确/过期均须当前付费分区、真实请求和五次复验；每任务24正确、0错，成本优势不预设。保持每epoch30000A/256tick、原VM 128块/64KiB及存储容量，无任务收入，首轮安装、空历史、每次CAS、读取、写入、所有产出和精确复演计费。记录任务版本、history CAS、实际选取字节、总费及每任务费。正常宿主NOOP等待epoch，重启续体为明确外部任务调度，非自主跨任务调度；目标序列预枚举开发测试，非盲测、非开放演化。G0 GO/G1,G2 NO-GO，待原生。

### 2026-12-08 — B39e.9b 验收及 B39e.9c 上下文混叠
- B39e.9b [CI #47972550565](https://github.com/iFrankStudio/OCEE/actions/runs/47972550565/job/147161970038) @bec2f34：原生1/1 (86.37s) 4持续轨迹8任务精确复演，e.9a回归1/1 (180.92s) 24轨迹。两臂各96正确/0错；静态/留存根100/105块、62306/64439字节，留存根18b20b3e676460e7348fdfc3248e66f4fbb50093f6a0d199c2153f34a1e6349c。每轨迹首任务19756/19969A；稳定次任务14194/13165A，总33950/33134A(-2.40%)，切换次任务12986/14167A，总32742/34136A(+4.26%)。实际经验v0空→v1[0,1]→v2[0,1]或[3,0]，每任务付费读写125A（含相应VM动作费）。生成次数稳定4/3、切换3/4；经验留存可有净收益也可损耗，不能外推混合环境收益；宿主调度同根重启及CAS版本元数据，非自主任务调度或开放演化。 [证据](./experiments/E001/evidence/B39e9b-same-world-retention-native.txt)。
- B39e.9c 冻结：检验上下文条件化是否能减少无条件历史错配。保留e.9b强静态与无条件留存根，新第三臂仅改变历史表示为实际第四样本输入||实际第五样本输入（前者为首轮真实请求，后者为已五标签复验的第二请求），当前第四输入与历史上下文完全匹配且历史成功探测为[0,1]时才交换静态首两位（其余相邻交换同旧），否则按原强静态顺序。当前语法的前两候选[3,0]、[0,1]覆盖全部406对，故此为两探测偏好学习，不是通用排序或自主选择上下文。保留稳定/切换两序列；新增上下文混叠负对照：共同三输入[0,2],[4,2],[5,2]，目标1→20，初始四代表[1,20,29,46]，首轮真实请求同[0,2,5,2]，残余[1,46]→[20,29]，二次探测优先[0,1]→[3,0]，相同上下文不能保证旧经验适用。三个序列×三臂9持续轨迹18任务；首任务各2次生成；次任务静态[2,1,1]、无条件[1,2,2]、上下文[1,1,2]（稳定/切换/混叠）。各臂144正确0错，全部实际付费、独立分区/五次复验、版本CAS、状态复演；计入额外上下文存储/读写/拼接费用，不预设净收益。30000A/256tick、128块/64KiB及存储约束不变，e.9b回归。历史仅输入，不携带目标/标签，宿主只调度任务。新上下文特征研究者预置，混叠边界经独立预枚举，非盲测，不宣称自主发现上下文。G0 GO/G1,G2 NO-GO，待原生。

### 2026-12-08 — B39e.9c 验收与 B39e.9d 完整证据匹配
- B39e.9c [CI #47975485676](https://github.com/iFrankStudio/OCEE/actions/runs/47975485676/job/147171699306) @ee4a38f：原生1/1 (187.06s) 9持续轨迹18任务精确复演，e.9b回归1/1 (82.35s) 4轨迹8任务。各臂144正确0错；稳定/切换/混叠累计A：静态33950/32742/32529，无条件33134/34136/33927，上下文33241/33139/34041；各臂总99221/101197/100421A。上下文相对无条件减少776A，但比静态多1200A（1.21%）；混叠仍多搜索一次，未出现错误发布。上下文根105块64851字节，f0d5e9e2f2b831af99508e43c4a134f7335105e7e379568a9519017ffcdbaff8；真实读写费用143–147A/任务。未证明混合环境持续学习净收益。 [证据](./experiments/E001/evidence/B39e9c-contextual-retention-native.txt)。
- B39e.9d 冻结：从仅外部输入上下文改为实际已取得的第四样本完整证据（VM JsonIndex返回的规范JSON字节，含输入及输出，不含任务版本或目标标识）||第五实际验证成功输入。新第四臂仅在当前第四样本完整证据相同且历史末尾[0,1]时交换候选首对；仍必须实际分区和五标签独立复验，历史不是答案。沿用e.9c三序列并新增相同证据不同目标序列：首目标19、次目标20，三输入[4],[0],[0,0]（次交换后两项），首轮请求[5]、输出7、残余[19,20]，目标不同但证据相同。原稳定19→28第四输出7→5，故更严格匹配可能损失跨残余迁移；原混叠1→20第四输出9→8，预期阻断错配；原切换不匹配。4臂×4序列×2任务=32任务，16持续轨迹；各臂192正确0错。首任务均生成2次；次任务按稳定/切换/混叠/同证据顺序：静态[2,1,1,2]，无条件[1,2,2,1]，输入上下文[1,1,2,1]，完整第四证据[2,1,1,1]。计入真实资源、历史字节与CAS、根安装、复验及精确复演；e.9c回归，30000A/256tick、128块/64KiB原约束不变。仅检验更严格证据匹配的适用性—迁移损失权衡，不将单条证据等同完整残余状态，不能声称消除所有混叠，也非自主发现索引。观察标签可用于记忆匹配但不直接决定发布；非盲测、宿主调度仍在。G0 GO/G1,G2 NO-GO，待原生。

### 2026-12-08 — B39e.9d 独立任务域诊断（非原生验收）
- 穷举长度1–2、字节0–5的42输入中68880个互异有序三元组×29代数代表，仅计初始4类、首轮最坏桶2、实际第四证据后2类且首/尾翻位均不能区分、确实进入生成循环的2490个目标/三元组组合（16种不同残余对）。强静态首探测[3,0]单独区分2406组合，余84组合需要[0,1]，占3.37%；无两者都失败或都成功者。原始输入上下文54种键，2种存在相反最佳顺序（共24组合）；第四证据键110种，当前有限域无相反顺序冲突，但5种键对应不同残余对。该枚举依赖研究者定义的语法、域与筛选条件，非随机真实环境分布，不可外推。均匀此有限条件域，强静态2574次生成调用；理想无开销且预知优先项的策略下限2490次，最多省84次（3.26%）。按e.9b单次搜索差约1100A作量级估计，平均最大可省37A/任务，低于e.9b/e.9c实测125–147A/任务的读写动作费（并非严格成本界，单次评分费用可能随输入/掩码变化）。后续不宜仅不断增加历史匹配复杂度；须考虑选择性启用/停用记忆、降低取证成本及扩大适用任务分布，待e.9d原生结果再定。独立JS已核算，Python复算脚本已提交但未原生执行。 [复算脚本](./experiments/E001/evidence/B39e9d-domain-order-reference.py)。

### 2026-12-08 — B39e.9d 验收与 B39e.9e 选择性留存
- B39e.9d [CI #48021211774](https://github.com/iFrankStudio/OCEE/actions/runs/48021211774/job/147322475739) @c12ec65：原生1/1 (259.00s) 16持续轨迹32任务精确复演；e.9c回归1/1 (145.10s) 9轨迹18任务。四臂各192正确0错，稳定/切换/混叠/同证据总费：静态33950/32742/32529/33776A，无条件33134/34136/33927/32960A，输入上下文33241/33139/34041/33067A，第四证据34333/33120/32916/33050A；四臂累计132997/134157/133488/133419A。完整证据比静态多422A(+0.32%)，阻断原混叠也牺牲跨残余迁移，真实相同证据换目标恢复1次搜索。证据根105块64716字节，053bdf767a1ffae2fbae7f4d8818e6d914f1968b1b28477d82e300307256ef9c，历史读写动作费142–145A/任务。未证明混合环境净收益。 [证据](./experiments/E001/evidence/B39e9d-evidence-retention-native.txt)。
- B39e.9e 冻结：选择性启用/留存（第一步，非自主经济评估）。基于独立参考2490组合，第四输入长度2的1920组合全部由强静态首探测区分；研究者预置通用门控：第四实际输入长度=2时跳过历史读取，直接原强静态顺序；其他长度仍按e.9d付费完整证据匹配。仅在五标签独立复验后且实际第五输入=[0,1]时写入经验，其他成功探测不覆盖历史。即使门控错判，仍保留8候选实际付费评价与复验。三臂强静态/无门控完整证据/选择性证据；两组三任务序列：RCR目标19→1→20，首/末沿e.9d同证据复现（[4],[0],[0,0]，末交换后两项），中任务三输入[0,0],[0],[0,1]；CCC同后三输入目标1→10→1。C任务初始[1,10,23,32]、第四[1,0]、残余[1,10]、默认[3,0]成功。6持续轨迹18任务，生成次数RCR静态/完整证据[2,1,2]、选择性[2,1,1]，CCC均[1,1,1]；历史读写次数RCR完整3/3、选择性2/2，CCC完整3/3、选择性0/0。选择性历史版本RCR 1→1→2、CCC 0→0→0，检查不被普通任务覆盖；版本元数据仅来自已审计的实际历史对象版本，不作为选取规则，付费CAS、同根同世界、精确复演；每臂144正确0错，全部费用，不预设净收益。30000A/256tick、128块/64KiB原约束，e.9d回归。门控在开发枚举域中选择，非盲测，不能推断一般输入长度与收益因果关系；没有自主发现门控，也没有自主预算估计或多条记忆管理。后续必须比较等信息无记忆条件化静态策略，避免把预设门控收益归因于学习。G0 GO/G1,G2 NO-GO，待原生。

### B39e.9e 验收与 B39e.9f 条件静态对照
- B39e.9e [CI #48077006604](https://github.com/iFrankStudio/OCEE/actions/runs/48077006604/job/147514552059) @6f6ad21：原生1/1 (159.26s) 6持续轨迹18任务精确复演，e.9d回归1/1 (258.22s) 16轨迹32任务。各臂144正确0错。RCR累计静态/完整/选择性46648/47142/46099A，CCC44229/44716/44567A，总90877/91858/90666A；选择性较静态省211A(0.23%)，较完整省1192A；RCR省549A、CCC多338A。选择性历史版本RCR 1→1→2、CCC 0→0→0，读写次数2/2和0/0；根107块65438字节，1795f154a4b52a35d6eac5b9090a4439272fd2a2681b927fed842716e820d0a5，保留原预算。开发序列有净收益但不能推广，门控本身为研究者先验。 [证据](./experiments/E001/evidence/B39e9e-selective-retention-native.txt)。
- B39e.9f 冻结：对照等来源信息的无记忆条件静态顺序（不是全域最优上下文静态）。第四实际输入长度=1时优先[0,1]，其余优先[3,0]，交换首对时保持e.9b相邻对置换；固定规则不读写历史，仍实际付费分区、五标签复验。保留强静态、选择性证据两臂，三臂四组三任务序列共12持续轨迹36任务。前两组RCR/CCC沿e.9e；后两组LCL与LCX：首任务目标1、初始[0,2],[4,2],[5,2]，第四[0,2,5,2]输出9；中任务同CCC目标1；末任务同首输入，LCL目标46(第四输出9)、LCX目标20(第四输出8)。独立参考残余[1,46]→[1,46]或[20,29]，需探测[0,1]或[3,0]。生成调用按RCR/CCC/LCL/LCX：强静态[2,1,2]/[1,1,1]/[2,1,2]/[2,1,1]；选择性[2,1,1]/[1,1,1]/[2,1,1]/[2,1,1]；条件静态[1,1,1]/[1,1,1]/[2,1,2]/[2,1,1]。各臂288正确0错，真实历史/版本/费用和完整复演；不预设全费收益。30000A/256tick、128块/64KiB不变，e.9e回归。该对照使用同一有限域长度诊断设计，并未穷举同证据静态映射，不能据此宣称超越所有非学习策略；新增序列也是开发验证而非盲测。G0 GO/G1,G2 NO-GO，待原生。

### B39e.10a — 精确分区代价优化（冻结，独立于e.9f待验收状态）
当前付费分区工具先交集3个7字节掩码与29代表掩码，再遍历54个序数（含25个必为非成员）。新工具仍执行同一掩码交集、真实预测及最大桶直方图，但将循环计数器作为29代表序列表下标，读取实际序数后检查位、计算预测；仅消除必为空的25次迭代，不缓存标签、答案或先验策略，不更改候选、门控、语法、VM计费或限制。遍历顺序保持原序数升序，因此对任何合法输入的最大桶相同；需原生验证。旧/新工具均用同一强静态顺序根（仅工具hash不同），沿e.9a A/B/C×双目标×双样本顺序，共24轨迹，均288正确/臂、0错，分区76次/臂（生成16次），核对真实每次输入、独立分区、请求、5次复验、24产出、安装/响应/运行全费、精确复演。增加每次分区动作的计费累计字段；不预设净收益，30000A/256tick、128块/64KiB及单次EXEC上限不变。此为研究者工程优化，不是个体自主发现；若降低一次取证成本，也会进一步降低记忆替代搜索的潜在收益。e.9f仍在CI，先保留其原始证据，不把此工程改进计为学习进展。G0 GO/G1,G2 NO-GO，待原生。

### B39e.9f 验收与 B39f.1 语法外反证
- B39e.9f [CI #48085559931](https://github.com/iFrankStudio/OCEE/actions/runs/48085559931/job/147544966747) @580d166：原生1/1 (286.97s) 12持续轨迹36任务精确复演；e.9e回归1/1 (148.02s) 6轨迹18任务。各臂288正确0错。RCR/CCC/LCL/LCX累计静态46648/44229/46751/45401A，条件静态44572/44361/46896/45541A，选择性46099/44567/46216/45890A；总183029/181370/182772A。选择性比强静态省257A，但比同来源长度诊断的条件静态贵1402A(0.77%)；LCL实际跨干扰保留获益但非普适。归档B39e.9探测顺序记忆主线，不再以样本内门控增量优化为主研究；保留机制、原生证据和负结果。 [证据](./experiments/E001/evidence/B39e9f-conditional-static-native.txt)。
- B39f.1 冻结（语法外反证，独立于e.10a优化）：现有唯一性及五标签复验仅保证固定54描述内相容，不保证现实任务属于语法。独立预枚举三组同五证据双环境，真规则为语法内代表或语法外函数：X 输入[1,1],[0],[0,0]，初类[2,11,23,32]、第四[0,1]、残余[23,32]、第五[3,0]、赢家32，语法外Len XOR XorFold XOR First；L 输入[4],[0],[0,0]，初类[1,2,10,11]、第四[5]、残余[1,2]、第五[0,1]、赢家1，语法外Len+Last；M 输入[0,0],[0],[1,0]，初类[1,2,10,11]、第四[0,0,1,0]、残余[1,10]、第五[3,0]、赢家1，语法外Len+Last+XorFold。前五真实标签在每对环境严格相同；原静态五复验根预计对语法外发布并在原24产出上错21/24/24，语法内全正确。新根仅在五独立复验后、规则发布前，将实际第五输入的两个字节交换形成第六挑战，实际付费写请求、宿主仅按请求追加真实标签、读回绑定输入、独立解释器EXEC比对第六真实标签；不符正常拒绝，不写规则/无后续产出。X/L/M第六输入分别[0,3]/[1,0]/[0,3]，必须与前五输入不同，预枚举三组外规则均不符。2臂×3对×2环境=12轨迹，旧根预期75正确69错，新根72正确0错、3正常拒绝。无正确规则/第六标签预装，独立审核真实输入、掩码、计费、所有请求CAS、六次复验、全费及精确复演；沿用原canonical分区（不依赖e.10a）、30000A/256tick、128块/64KiB。为容纳挑战路径两根同样禁止未涉实验的3/4标签发布路径，紧凑命名。反证只检验该构造负域、不能证明任意域外规则识别；不能声称生成新语法或开放式演化，反证生成算法为研究者预置，非盲测。后续目标才是受控语法扩展及重新验证，而非记忆提高。G0 GO/G1,G2 NO-GO，待原生。

### B39e.10a 验收及 B39f.1.1 容量修复
- B39e.10a [CI #48086842993](https://github.com/iFrankStudio/OCEE/actions/runs/48086842993/job/147549531753) @eeeeae7：原生1/1（173.12s），24轨迹精确复演，e.9a回归1/1（175.66s）24轨迹。旧/新各288正确0错、76次实际分区、安装69024/69216A，分区动作累计91406/69138A（-24.36%），总225702/203626A（-9.78%）。新根80d765025f813dbda14eb1165a9af2a16edf2286c7f970abd9f8ea4cb600f8b5，102块。工程改进非自主发现。
- B39f.1 [CI #48087801998](https://github.com/iFrankStudio/OCEE/actions/runs/48087801998/job/147552966850) @d77672d：整体失败（48.97s），旧根6轨迹精确复演，语法内72正确，语法外3正确69错（21/24/24错），总112410A；旧根100块61670B，新根109块65849B，超64KiB 313B，校验拒绝，新根未执行。归档失败，不把预期拒绝计入原生结果。
- B39f.1.1 @ce7c4e0：仅缩减未使用的上下文参数与控制流传参。原learn_save只需描述符80，移除70/71并同步两臂所有入边；挑战准备仍读取实际样例，后续仅携带描述符、挑战输入及必要反馈，不改变生成、付费请求、读回、独立复验、拒绝条件或冻结矩阵。原64KiB/128块、30000A/256tick不变，待重验实际尺寸、行为与成本。G0 GO/G1,G2 NO-GO。
[分区证据](./experiments/E001/evidence/B39e10a-sparse-partition-native.txt)；[容量失败证据](./experiments/E001/evidence/B39f1-capacity-failure.txt)。

### B39f.1.1 验收与 B39f.2a 扩展语法工具
- B39f.1.1 [CI #48092399251](https://github.com/iFrankStudio/OCEE/actions/runs/48092399251/job/147569253519) @8e435c5：原生1/1（76.74s），12轨迹精确复演。原根100块61620B、反证根109块65375B（较失败版65849B少474B），保持64KiB。旧75正确69错、0拒绝，总112392A；新72正确0错、3拒绝，总106831A，语法内总57491A vs56196A（反证增加1295A）；语法外不产出，节费不可称同产出效率。新根7fbc097fd2fa3a3e48391f0c4ee5ccd160310428a2853c6db7612598eba34d39。真实请求交换第五输入字节，六次复验前后证据一致。开发负域有效，不能保证一般域外识别。 [证据](./experiments/E001/evidence/B39f1.1-falsification-native.txt)。
- B39f.2a 冻结：受控扩展语法的付费工具校准，暂不集成活动根。描述符4字节[op,a,b,c]，op=Add/Xor统一结合，a<=b<=c，a,b∈0..3，c∈b..4，特征[Len,XorFold,First,Last,0]，4为无第三项的中性占位。2×(10双项+20三项)=60个语法描述，不保证全域代数类唯一。新工具在真实标签JSON上计算四种通用特征，输出60位8字节掩码，独立解释器以真实4字节描述||输入执行；均为原VM普通程序，未预置目标答案、不改世界/VM。三组f.1语法外夹具、另各自第七标签置10的无解对照，共6轨迹；输入使用f.1已取得的六证据，宿主本阶段仅作夹具和选择审计，非活动VM自动扩展。第七输入由第六输入追加其首字节（X/M=[0,3,0]、L=[1,0,1]），宿主构造，未来活动根须付费生成与请求。冻结六标签相容描述X两个[1,0,1,2]和[1,0,3,4]；L唯一[0,0,3,4]；M唯一[0,0,1,3]。第七真实标签0/4/6后各唯一；对照第七10使交集为空。真实普通EXEC逐标签返回掩码、宿主核对每位并求交集，唯一才付费保存描述、读回、解释器7证据及24新输入独立复验；空集合不保存不产出。30000A/256tick，原64KiB/128块，实际安装、调用及全费、精确复演；原f.1.1回归。该实验为扩展表达的原生工具前置，非自主发明特征、语法、自主选择、主动第七取证或真实生产；后续必须把反证触发、实际新取证、交集、独立复验、发布放回同一活动个体，并加固定扩展语法强基线。G0 GO/G1,G2 NO-GO，待原生。

### B39f.2a 验收及 B39f.2b 活动恢复根
- B39f.2a [CI #48104930958](https://github.com/iFrankStudio/OCEE/actions/runs/48104930958/job/147613974225) @11206e3：原生1/1（3.58s）6轨迹，f.1.1回归1/1（90.70s）12轨迹。3恢复72正确0错、3无解拒绝，全部复演。filter 16101B/解释器1550B，正例全费6024/6024/6028A、负例4670/4670/4674A，过滤3544/3544/3546A；未含前序反证，宿主交集/选取成本未计。六、七证据相容描述如冻结。 [证据](./experiments/E001/evidence/B39f2a-expanded-grammar-native.txt)。
- B39f.2b 冻结：分离的活动恢复根（衔接前置，不是已连接f.1同一续体）。初始真实六标签和f.1已得旧候选描述作为开发夹具；两工具及根普通安装。活动VM真实读取六标签与旧描述、旧解释器付费EXEC第六输入并比较真实输出，仅不符才继续；相符控制正常返回0，不扩展、不发布。VM根据第六输入追加其首字节生成第七请求，宿主仅响应实际请求付费CAS追加标签，VM读回并绑定输入；随后7次扩展筛选付费EXEC，VM自身逐字节AND累积60位，付费通用唯一选择器从实际掩码计数，返回唯一描述或空；仅唯一才由活动VM逐7真实独立解释器EXEC复验，普通WRITE新规则、READ回并24次实际付费解释执行。3组外规则正例、3组第七真实标签10的无解控制、3组旧语法内对照，共9轨迹；正例24正确/组、其余不发布新规则，0错；无解第七10是夹具的可信标签定义（仅此输入改变），非噪声识别。保持原30000A/256tick、64KiB/128块；计入安装/请求/所有工具/复验费用、余额和精确复演。宿主只提供六证据、旧候选前置夹具及响应第七请求，独立审计，不做在线筛选交集或选择；研究者预装扩展语法及通用选择器，仍非自主发明、非同一f.1连续恢复、非收入。待原生后才集成真实反证到恢复的控制交接，并与固定扩展语法比较。

### B39f.2b 验收与 B39f.2c 自主模块交接
- B39f.2b [CI #48207518094](https://github.com/iFrankStudio/OCEE/actions/runs/48207518094/job/147975058814) @4c96676：原生1/1（14.51s）9轨迹，f.2a回归1/1（3.64s）6轨迹。恢复72正确0错，三无解、三相符控制均无新发布，全复演。正例全费12287/12272/12295A，无解8989/8977/8991A，相符3885/3874/3877A；根15008B/36块，选择器20923B。根214571567bb6c741c2ac204ce1cab6120b7b4a0fa079badebf0dbc02cbae6ec7。旧候选及六证据仍由宿主提供。 [证据](./experiments/E001/evidence/B39f2b-active-recovery-native.txt)。
- B39f.2c 冻结：同世界自主模块交接。避免合并两个根触及64KiB/128块，使用现有普通付费/self/active CAS(0→1)，仅五次独立复验后活动原学习根自行WRITE旧候选/self/b39-old-candidate（未发布规则），再切换至预装的阶段二根。阶段二真实READ旧候选与五标签，根据实际第五输入交换两字节生成第六请求，宿主仅响应CAS标签；真实READ绑定第六输入、旧解释器EXEC对比。相符时发布旧规则并24正确；矛盾才走已验证f.2b第七请求/扩展筛选/交集/唯一选择/七复验/新规则发布与24产出。3组语法内、3组语法外、3组第七10无解，9轨迹，预计144正确0错、3无解拒绝。启动只有前三真实标签及通用模块、无旧描述/后续标签，宿主不写候选/规则/active（初始安装例外），不提供目标给VM；普通自主tick，严格审计实际切换时刻、同actor、对象版本、无重置世界/预算、全部费用与精确复演。切换是已有合法内核动作，续体有意重启，不声称同一程序计数器；模块hash及切换策略预置，不能称自主设计新语法。不修改世界规则、30000A/256tick、64KiB/128块每程序、原存储上限。若容量或额度不足则归档失败，不增加资源。此轮实现先分阶段，尚待完整集成矩阵。G0 GO/G1,G2 NO-GO。

### B39f.2c 验收与 B39f.2d 固定并集对照
- B39f.2c [CI #48214394679](https://github.com/iFrankStudio/OCEE/actions/runs/48214394679/job/147998396852) @47be255：原生1/1（75.54s）9轨迹、f.2b回归1/1（14.84s）9轨迹，全部精确复演。语法内72正确、恢复72正确、无解3拒绝、0错。全费内22054/22888/21785A、外27623/28645/27562A、无解24325/25350/24258A，累计224490A；安装各8757A、主动CAS切换各29A。学习根53405B/83块、恢复根20925B/50块，原约束不变。宿主仅初始安装和真实请求响应，旧候选及切换由活动个体产生。续体有意重启，非同一PC，模块和切换先验仍在。 [证据](./experiments/E001/evidence/B39f2c-module-handoff-native.txt)。
- B39f.2d 冻结：直接固定并集强对照。原54描述的29代表与扩展60描述取并，按符号加法系数、XOR奇偶及外加Len深度化简去重，旧代表优先；57规范描述（29旧+28新），5字节[tag,4描述]，不依赖观测输出去重。固定并集VM工具真实逐标签筛选、活动根AND交集、唯一选择、独立解释器复验，7证据后才发布。从同一三初始证据、同一真函数及第七原挑战点的负例标签定义（X/M [0,3,0]、L [1,0,1] 输出10，其他输入照原真函数），活动根依次固定生成4个新输入[0,3,0],[1,0,1],[3,0],[0,3]（研究者预置强探测序列，均不同于三初始），真实请求、CAS响应、读回绑定；不提前终止，7次实际筛选+唯一选择+7复验+24实际解释执行。3内/3外/3无解，独立枚举预期144正确0错、3无解拒绝；原f.2c回归，比较全费、调用、安装及存储。两臂查询顺序/探测策略不同，故仅比较这两套完整预置架构，而非分离语法扩展的因果效应；负例同函数只在指定挑战点改标签，两臂均取到，非盲测；直接并集工具有同等表达覆盖（仅已证明符号恒等去重，未声称穷尽所有输入域等价）。不增加30000A/256tick/64KiB/128块和存储。G0 GO/G1,G2 NO-GO，待原生。

### B39f.2d 验收与 B39f.3a 运行时构造
- B39f.2d [CI #48216539655](https://github.com/iFrankStudio/OCEE/actions/runs/48216539655/job/148005712910) @e6d37a5：原生1/1（25.29s）9轨迹，f.2c回归1/1（72.59s）9轨迹。各144正确0错、3拒绝、精确复演。固定并集内12969/12722/12724A、外12597/12599/12599A、无解8882/8876/8883A，合计102851A vs 224490A（-54.19%）。安装各3616A，根13630B/32块、filter15276B/selector21041B/interpreter7542B，最终存储57754–57760B。两架构查询不同，不作单因素归因。关闭预置语法切换的成本优势主张，保留反证和模块交接能力。 [证据](./experiments/E001/evidence/B39f2d-union-baseline-native.txt)。
- B39f.3a 冻结：运行时局部表达式构造（先恢复根前置校准）。对四个旧候选序号1/10/19/28，初始三输入[0,0],[0],[1,0]，前序独立枚举其第四[0,0,1,0]、第五[3,0]、第六[0,3]；真函数为旧表达式整体 XOR Last（1/19）或 Add Last（10/28），前五证据相同、第六真实反证，新增第七[0,3,0]由活动根实际请求；四真规则在原29代表和扩展60描述的并集中对七证据均无解（独立JS枚举），且同样在f.2d固定探测输入上无解。此阶段宿主只预装实际旧描述与六证据，继承f.2b反证门控；矛盾后运行时从旧4字节描述构造6字节新描述[old4,op,feature]，通过有界计数器0..7与Div/Mod、PackByte、Concat生成，不安装任何8个完整候选表。op为Add/Xor，feature为Len/XorFold/First/Last；VM逐候选对7真实证据实际付费EXEC，首个不匹配跳过，唯一个相容者才独立复验并WRITE、READ、24次实际产出。筛选/复验两个通用解释器分别采用动态位掩码选择和分支选择组合（共享特征读取，宿主直接真函数独立审计）。4恢复+4无解（第七真实值99）+4无反证控制=12轨迹，预期96正确0错、4拒绝、4不扩展。原30000A/256tick/64KiB/128块、全费、精确复演；f.2d回归。新构造仍为研究者预置的有限单次追加编辑算子，不声称开放式演化或新原语发明；旧描述/六证据夹具尚非连续交接，下一步集成和同证据强基线。若原生预算或校验失败如实记录。G0 GO/G1,G2 NO-GO。

### B39f.3a 验收与 B39f.3b 端到端构造
- B39f.3a [CI #48217295917](https://github.com/iFrankStudio/OCEE/actions/runs/48217295917/job/148008292767) @ebfd988：原生1/1（17.53s）12轨迹，f.2d回归1/1（25.44s）9轨迹。4恢复96正确0错、4无解拒绝、4相符不扩展，全复演。序号1/10/19/28正例9054/9054/9059/9059A、负例5305/5305/5310/5310A、相符1712/1712/1717/1717A，安装各1564A。每次扩展生成8候选，实际筛选27次；正例再7次独立复验，根15149B/39块，筛选解释器1794B、复验2019B。初始旧候选及六证据仍为夹具，非端到端。 [证据](./experiments/E001/evidence/B39f3a-runtime-expression-native.txt)。
- B39f.3b 冻结：从三标签自主学习至运行时构造的端到端集成。复用f.2c学习根与主动CAS交接机制，恢复模块替换为f.3a运行时构造，保持第五真实输入交换字节生成第六挑战，相符发布旧4字节描述、矛盾才生成第七输入及8个6字节候选；旧候选必须由五次付费独立复验后的学习根写入，禁止宿主预装旧候选或任何后续标签。f.3a序号1/10/19/28×原语法有效/可恢复/第七99无解，12轨迹；第四[0,0,1,0]、第五[3,0]、第六[0,3]、第七[0,3,0]，全程真实请求及付费响应，原语法有效96正确，恢复96正确，4无解拒绝，合计192正确0错；扩展时27次候选筛选，唯一候选7次独立复验、发布读回24实际产出。非扩展不调用新解释器。沿用原canonical分区、30000A/256tick、64KiB/128块每程序、原存储上限。逐动作审计掩码、分区、旧候选、CAS、筛选顺序、独立预测、全费与精确复演。f.3a回归；若资源不足则保留失败而非放宽限制。仍非新原语发明，不主张开放式演化，后续需同证据同假设空间强对照，及多次结构编辑。G0 GO/G1,G2 NO-GO。

### B39f.3b 验收与 B39f.3c 二阶构造
- B39f.3b [CI #48217731367](https://github.com/iFrankStudio/OCEE/actions/runs/48217731367/job/148009770511) @2952172：原生1/1（80.64s）12轨迹、f.3a回归1/1（14.65s）12轨迹，全精确复演。内96正确、外96正确、4无解拒绝、0错。序号1/10/19/28内19620/19640/19807/19830A、恢复24321/24341/24388/24411A、无解20572/20592/20639/20662A；安装各6592A、主动切换各29A。学习根53405B/83块、恢复21066B/53块。旧候选由活动根真实写入，不由宿主预置。单次追加算子仍为先验。 [证据](./experiments/E001/evidence/B39f3b-runtime-handoff-native.txt)。
- B39f.3c 冻结：零相容触发二阶构造（分离恢复根前置，保留f.3a夹具边界）。沿f.3a旧序号1/19、六初始证据，真函数为旧表达式+Last+Last；前五一致、第六反证；实际请求第七[0,3,0]后，8种单编辑全部不相容，真实筛选26次，VM只在相容数=0时追加第八挑战：实际第三标签input[1,0]的首字节[1]（此前未观测），付费CAS响应并读回绑定。运行时按计数器0..63构造两次[op,feature]，不预装候选表；先检查第六、第八，再依次0,1,2,3,4,6索引（共8次，顺序固定以优先反证），首个不符即淘汰，64全部检查、唯一才由独立分支式解释器逐8标签复验并保存、读回、24实际产出；两组正例预期深度二筛选87/83次，唯一[old4,0,3,0,3]；两组负例同函数仅第八值99，深度二无解；两组原f.3a单编辑正控制，27次单层筛选唯一，直接7复验及24产出，不请求第八、不构造二层；共6轨迹96正确0错、2拒绝。若一层多个相容者保守拒绝，不把歧义视为无解；候选搜索完整性与筛选调用严格审计、精确复演，原30000A/256tick/64KiB/128块及存储不变，费用全部实际计量。旧候选及六证据由宿主提供、探测规则/编辑算子及最大深度2是预置，非持续开放演化；二层若资源不足保留失败，之后再接入端到端并建立同搜索空间基线。f.3a回归。G0 GO/G1,G2 NO-GO。

### B39f.3c 验收与 B39f.3d 批量筛选
- B39f.3c [CI #48218376286](https://github.com/iFrankStudio/OCEE/actions/runs/48218376286/job/148011922737) @77589cb：原生1/1（28.64s）6轨迹、f.3a回归1/1（11.34s）12轨迹，精确复演。二阶两正例48正确，单阶两正例48正确，2拒绝、0错；序号1/19二阶全费24296/23741A（26+87/83筛选），负17995/17440A（26+72/68筛选），单阶10173/10178A（27筛选）。安装各2683A、根28181B/70块、深筛2169B、深验2613B。恢复模块本身近预算，直接接入f.3b前序估计超30000A，不当作实测失败。 [证据](./experiments/E001/evidence/B39f3c-second-depth-native.txt)。
- B39f.3d 冻结：仅优化二阶筛选（与f.3c同6轨迹、相同六证据旧描述夹具、取证与唯一性规则）。单阶27/26次真实筛选保持；零相容才请求第八。二阶按单样例执行普通VM纯函数，输入真实旧4字节||样例JSON，动态计算旧表达及四特征，一次生成8个中间数值及64个二次表达值并与实际标签比较，返回64位8字节掩码。候选索引由两次编辑的笛卡尔积确定，无预装完整描述符表；活动VM对八实际掩码逐字节交集，付费唯一选择器仅从真实旧描述与最终掩码计算唯一索引并用Div/Mod/PackByte/Concat构造8字节描述。独立分支解释器原8标签复验及24实际输出保持；原64个候选均评估，不作早停近似。两二阶正48正确、两单阶正48正确、两负拒绝、0错，8次批量筛选+1选择/二阶，单阶无新调用。每个掩码逐位独立审计，精确复演、安装/运行/全费与原f.3c比较；30000A/256tick/64KiB/128块及存储不变。该工程优化是预置并行展开数值计算，不是个体自行发现算法；未扩大假设空间，也不宣称端到端已达到预算。f.3c回归。G0 GO/G1,G2 NO-GO。

### 2026-12-09 — B39f.3d 验收与 B39f.3e 紧凑唯一选择器
- B39f.3d [CI #48219673346](https://github.com/iFrankStudio/OCEE/actions/runs/48219673346/job/148016332858) @ceeeaf4：原生1/1 (35.60s) 六轨迹、f.3c回归1/1 (45.43s) 六轨迹，精确复演。二阶48正确、单阶48正确、2无解拒绝、0错。序号1/19二阶总费18749/18756A（旧24296/23741A，合计-21.93%），负14532/14539A（旧17995/17440A），单阶12504/12509A（旧10173/10178A）。安装5014A vs 2683A，二阶8次批量筛选及1次选择，完整64位逐样例审计；原逐候选87/83次。根3a0dc668b6e469d6a4d285f5b91a0cbaaa3c1c37c706e5ff8844b3288524d0d6，28574B/69块，批筛16630B、独立深验2613B、选择器22407B。单阶净损，不能宣称通用效率改善或端到端预算已解决。
- B39f.3e 冻结：仅替换二阶唯一选择器，不改批筛、根控制流（除工具hash）、候选空间、取证/复验及原六轨迹。逐8字节计算非零字节数、字节内 x & (x-1) 累加；仅非零字节数=1且累加=0方可选择。唯一时从非零字节偏移和合并字节的0xAA/0xCC/0xF0分组位计算ordinal，按原算术构造描述；空/多相容均返回空。以原f.3d为强配对回归，逐掩码、输入、选择、8标签复验、24产出、全费用和重放不变；独立参考覆盖0、全部64个单bit及2016个双bit。预期选择器更紧凑、减少预装代价，不预设端到端可行或净费用优势。30000A/256tick、64KiB/128块与原存储上限不变。工程优化非个体自主发现；G0 GO/G1,G2 NO-GO。

### 2026-12-09 — B39f.3e 验收与 B39f.3f 端到端二阶预算试验
- B39f.3e [CI #48221686004](https://github.com/iFrankStudio/OCEE/actions/runs/48221686004/job/148023190034) @3972985：紧凑原生1/1(31.32s)六轨迹，f.3d回归1/1(34.67s)六轨迹。各96正确0错、2拒绝、全部精确复演。选择器22407→5965B(-73.38%)，安装5014→3986A，二阶17226/17233A，负13009/13016A，单阶11476/11481A；比f.3d二阶各少1523A，单阶少1028A。根9c235383b7314359778414d1c27abd7f850ca9baf4bba8c19d369dd04c91ca99，28574B/69块。独立宿主边界校验2081组通过（非全部原生）。仍有单阶预装负担。
- B39f.3f 冻结：用f.2c既有主动交接包装f.3e恢复根，前序采用已独立验收e.10a稀疏精确分区（同接口、同掩码及最大桶值）。仅三真实初始标签，旧候选由同actor五次复验后自主写入，主动CAS切换，真实六/七/八标签依次请求及绑定，宿主不提供候选或提前标签。序号1/19×原语法有效、单编辑Xor Last、二编辑Add Last+Add Last、二编辑第八标签99无解，共8轨迹；按模式先跑控制再二阶，预计6正轨迹144正确0错、2无解拒绝。每一动作、掩码、选择、发布、产出、余额、完整复演独立核验；不增加30000A/256tick/64KiB/128块或存储，不允许epoch补充。二阶预算仍可能不足，失败必须记录，不改冻结目标或将资源受阻误算语义无解。f.3e回归；仅验证有限结构编辑闭环，先验及非盲测限制保持。G0 GO/G1,G2 NO-GO。

### 2026-12-09 — B39f.3f 预算失败与 B39f.3g 单阶批筛优化
- B39f.3f [CI #48233800145](https://github.com/iFrankStudio/OCEE/actions/runs/48233800145) 真实失败，不是通过：前两类控制轨迹全部完成（原语法 20,300/20,487A；单阶扩展 25,001/25,068A）。二阶正轨迹 ordinal=1 在 step116、已用29,991/30,000A 时 Gas 拒绝；8次二阶批筛、1次选择已完成，24次持久化后产出验证仅完成19次。无错误发布；负例未运行。明确归因为完整生命周期预算不足，不得提升预算或将Gas失败记作语义无解。学习根53,405B/83块、恢复根34,491B/83块，安装9,030A。
- B39f.3g 实施：把原先逐个一阶候选执行（实际26次Exec）改为每个观察标签一次批量一阶筛选（7次Exec），每次在VM内并行计算8个一阶候选的匹配位图，再在VM内求交；唯一时VM解码并复验，零候选才进入二阶。宿主仅作独立审计，不向个体传候选或答案。二阶8次批筛、紧凑选择器、24次持久化后产出验证、30,000A/256tick/存储限制不变。独立审计按两个ordinal验证一阶掩码交集应为单阶目标位或零位。新原生CI #48236629244 @7fb89f4 等待运行，未验收。已修正该专用workflow，使相关autonomous_pilot源文件变更也触发CI。

- B39f.3g 实施修正：首次原生编译暴露 VM 的 EqU32 产物是 Bool、不能参与 U32 位图累加；已改为8级显式 Bool 分支，在VM内累积位图，避免类型强转/宿主代算。新提交 @d4e9e28 已通过编译并进入原生测试步骤；[CI #48236991238](https://github.com/iFrankStudio/OCEE/actions/runs/48236991238) 运行中，端到端预算和位图语义仍未验收。


### 2026-12-09 — B39f.3g 原生验收与预算内二阶恢复
- B39f.3g [CI #48236991238](https://github.com/iFrankStudio/OCEE/actions/runs/48236991238) @d4e9e28：原生端到端测试1/1通过（85.47s），紧凑二阶选择器回归1/1通过（31.46s）。原生轨迹覆盖 ordinal 1/19 × 原语法、单阶扩展、二阶扩展、二阶无解负例，共8条；两组二阶正例各完成8次二阶批筛、1次唯一选择、24次持久化后输出验证，正确24/24、错误0，均发布且精确重放。总费29,302A/29,371A，距30,000A仅698A/629A。两组二阶无解负例均拒绝发布，未发生错误发布，总费25,085A/25,154A；原语法控制20,903A/21,090A，单阶扩展控制23,427A/23,494A。二阶轨迹每个标签的单阶批筛7次（single_batches=7），二阶批筛8次；宿主独立审计通过。
- 结论：在固定预算内首次完成端到端二阶恢复，但预算余量不足2.4%，只能称为两ordinal上的预算内可复现，不足以声称鲁棒或普遍可行。不能提高预算；下一阶段先做预算剖析与边界扰动/更多ordinal复验，检查最坏轨迹和失败是否可归因于资源，而非将资源拒绝误判为语义无解。另一个 compact_depth 回归测试输出的 first_calls=26 属于独立旧夹具，不是原生handoff轨迹的 single_batches 计数；两者不可混为一谈。
- 能力边界不变：旧候选/有限编辑算子/深度上限和查询结构仍含研究者先验；该结果验证受限结构搜索与恢复闭环，不代表开放式演化、原语自创或真实生产任务能力。G0 GO，G1/G2 NO-GO。


### 2026-12-11 — B39f.3g ordinal 扩展验收与语义重叠
- [CI #48245155273](https://github.com/iFrankStudio/OCEE/actions/runs/48245155273) @a2d656f：4×4矩阵首次运行失败，原语法四轨迹和单阶ordinal=1通过；ordinal=10单阶Xor Last在七证据上仍与固定并集的描述相容，宿主前置语义隔离断言失败，未进入该轨迹世界执行。非Gas失败。
- [CI #48704096181](https://github.com/iFrankStudio/OCEE/actions/runs/48704096181) @b3186d4：原生端到端1/1(99.15s)，紧凑二阶回归1/1(19.56s)。16计划场景中15实际轨迹（11正例264/264正确、0错，4无解正确拒绝，全部精确重放），1语义不适格（ordinal=10、单阶Xor Last、并集相容描述数1）单独列出，不计成功亦非运行失败。序号1/10/19/28全费：原语法20903/20923/21090/21113A；单阶23427/不适格/23494/23517A；二阶29302/29319/29371/29390A；二阶无解25085/25103/25154/25174A。各二阶8次批筛、1次选择；四正例均24次持久化后验证通过。最小预算余量610A（2.03%）。原30000A/256tick及存储限制不变。固定seed=129及开发夹具，非随机种子鲁棒性或盲测；七证据并集相容不证明全域等价。
- 下一步保留该不适格场景为明确的前置诊断（禁止任意跳过新增异常），补充ordinal=10的Add Last单阶正例（沿f.3a已用的真函数），不修改原矩阵已有成功轨迹或资源预算。新增正例需真实CI验收，尚不计成功。先验边界不变，G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3g 补充正例验收与重叠诊断
- [CI #48704867232](https://github.com/iFrankStudio/OCEE/actions/runs/48704867232) @41468f1：原生1/1(199.37s)，紧凑二阶回归1/1(31.71s)。ordinal=10 Add Last补充正例23447A、24正确0错、7次单阶批筛/7次复验、精确重放；原15有效轨迹费用和结果不变。实际16轨迹、12正例288正确、4无解拒绝、全部精确重放；另1重叠场景仍未执行。最大费用29390A，最小余量610A。
- B39f.3h 诊断 @8af75cb：保留原ordinal=10 Xor Last重叠场景及其七标签固定并集相容数=1的断言，改为单独诊断层继续真实世界执行，仍要求局部单编辑唯一、实际发布后24验证与精确重放；同时宿主独立核对并集唯一相容描述在完全相同24输入上的预测正确/错误数，不给活动个体候选或诊断结果。并集对照为宿主语义审计，不是同成本原生对照；如局部歧义则真实失败，不能静默跳过。预期16原有效轨迹不变，新增1重叠诊断轨迹不计语法隔离成功率；暂未验收。保持预算、工具、世界规则不变。
- 初步seed审计：World::new设置rng_state=config.seed，公共环境和其他任务有基于seed的标签及样本生成，但此handoff夹具的truth、输入、标签由测试确定性构造，单纯更换seed不等同于任务分布泛化。优先诊断可辨识性，而非将无效seed变化包装成鲁棒性证据。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3h 验收与 B39f.3i 同空间固定语法审计
- [CI #48708203618](https://github.com/iFrankStudio/OCEE/actions/runs/48708203618) @8af75cb：原生1/1(162.51s)，紧凑二阶回归1/1(27.78s)。17真实轨迹、13正例312正确0错、4拒绝、全部精确重放；原16有效轨迹不变。额外重叠诊断ordinal=10 Xor Last全费23447A，24正确0错。固定并集唯一相容描述[1,1,0,1,3]在同24输入也24正确0错，未计原生对照成本；不主张动态追加带来该场景的新表达能力，亦不由有限预测相同推断全域等价。
- B39f.3i 冻结 @a53849f：对原17场景保持世界执行完全不变，新增宿主离线同证据审计。固定语法覆盖29规范旧描述×(1+8+64)=2117个0/1/2编辑描述，按实际取得的全部标签筛选，统计各深度相容数、有限预测签名数及与真函数一致的描述数。诊断输入包括原24长输入以及字母表{0,1,2,3,127,128,255}的全部长度1至3序列，剔除观测输入，最多423项。正例要求真函数签名存在；负例记录相容数而不预设全空间无解。负例仍是指定标签改写，有限签名比较以未改写真函数为参考。此为宿主分析，非世界付费搜索、非自主新取证、非盲测，不比较固定语法与局部搜索的算力成本；旨在分辨旧候选约束的贡献与跨先验歧义，为下一阶段同空间强基线及主动辨识设计提供依据。原预算、程序及17轨迹不变，尚待CI。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3i/3j 验收、审计纠偏与 B39f.3k
- [CI #48709563751](https://github.com/iFrankStudio/OCEE/actions/runs/48709563751) @a53849f、[CI #48709774078](https://github.com/iFrankStudio/OCEE/actions/runs/48709774078) @bec6fce 均通过；后者端到端1/1(119.57s)，紧凑选择器回归1/1(20.44s)，17轨迹原费用不变，312正确、0错、4拒绝、精确重放。匹配固定空间2117描述：四二阶正例各[0,0,1]相容且416个未观测检查输入签名全正确；四负例各[0,0,0]。单阶Xor Last序号1/10/19/28相容描述4/3/7/2，有限签名3/1/4/1，正确签名对应描述2/3/3/2；补充Add Last相容2、签名1、正确描述2。原语法模式审计发现错误：原夹具额外构造q4但实际仅取得六标签，宿主审计误纳第七标签，故先前该模式全空间相容数作废；不影响真实VM轨迹、二阶及单阶审计。@ea9471d 修正宿主审计仅使用实际观测前缀，原语法6标签，其余7/8标签，待重新统计。
- 最昂贵二阶轨迹ordinal28：29390A/102步，安装9633A、查询分区5487A、二阶批筛4983A、输出3103A、旧筛1849A、一阶批筛1188A、扩展复验1053A、旧复验1002A、其他1092A。安装+分区+二阶批筛=20103A(68.4%)。按实际tick分组，工具调用费用含根执行开销，所有阶段加安装、环境响应与实际余额完全对账；四二阶正例均102步、余量610–698A。不能将宿主枚举计为世界内搜索。
- B39f.3k @2c5c60b、@ea9471d：保留旧二阶批筛工具及紧凑选择器回归，仅在端到端handoff使用紧凑批筛变体。原64个候选的高位提取 And(x,0x80000000) 后再除以0x80000000，在U32域与直接除法完全相同，因此移除64条冗余And并重连其Div输入；保留原有前向预测、等值判定的既有输入域约束、全部64位、真实8标签调用与复验、24输出、资源上限。原等值判定本身并未因此扩展到任意U32标签域；不把此优化称为通用算术校验或个体自主发现。预期减少工具安装和调用开销，实际净收益待CI与原17轨迹配对验证。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3k 验收与 B39f.3l 因式分解筛选
- [CI #48721094708](https://github.com/iFrankStudio/OCEE/actions/runs/48721094708) @ea9471d：端到端1/1(116.93s)，紧凑选择器回归1/1(20.25s)。17真实轨迹、312正确、0错、4拒绝、精确重放。安装9633→9501A；四二阶正/负轨迹每条少644A（安装132、8次批筛512），其余每条少132A。二阶正全费28658/28675/28727/28746A、负24441/24459/24510/24530A，最小余量1254A(4.18%)；ordinal28二阶筛选4983→4471A。全部102步正二阶不变。原语法审计已纠偏为6实际观测、418检查输入：序号1/10/19/28相容[1,2,14]/[1,1,13]/[1,6,21]/[1,1,8]，有限签名2/2/13/4、正确描述14/14/9/7；其他模式审计不变。
- B39f.3l @7176dac、@1402da9：保持所有64位及顺序，按第二次编辑预计算8个逆目标，避免对每个一阶值重复计算第二次编辑。有效旧描述与非空长度<=255的输入使二阶预测<=1530；对标签>=2048直接返回全零。其余标签使用Add逆目标(label-feature) mod 2048、Xor逆目标label^feature，再对8个一阶值逐项精确比较；两数均在0..2047，旧有高位零检测在此域精确。此推导不扩展输入长度或描述符契约。保留原17世界轨迹及全局宿主审计，新增ordinal28第八标签0x80000000负例，要求所有候选位精确为零及正常拒绝、不发布、复演；不是噪声辨别能力。旧工具和旧紧凑选择器回归保留。预计减少每标签重复运算，实际净安装/全费收益尚待CI；仍为研究者工程优化，不是个体自主发现。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3l 验收与 B39f.3m 分区索引优化
- [CI #48722462342](https://github.com/iFrankStudio/OCEE/actions/runs/48722462342) @1402da9：原生1/1(163.26s)、紧凑选择器回归1/1(27.13s)。18轨迹、312正确0错、5拒绝、精确重放。安装9501→9435A，正常二阶每条比3k少442A（安装66、批筛376），非二阶少66A。四二阶正28216/28233/28285/28304A，负23999/24017/24068/24088A；最大轨迹102步、最小余量1696A(5.65%)，二阶批筛4471→4095A。新增ordinal28极端U32标签0x80000000负例23767A/68步，八次批筛、一次选择、零相容、正确拒绝无发布、精确复演；不代表噪声识别。旧工具回归保持，原有限域约束不变。
- B39f.3m @6cd6e6e、@bb6d1e9：分区工具从已验收稀疏版本派生，按29个静态规范代表预计算掩码字节偏移与位权，扫描时直接读取索引；仅活跃代表在预测块解码实际ordinal，原掩码求交、真实查询特征、预测值、直方图及最大桶完全保留。无标签、目标答案或探测策略预计算，不改变世界/VM计费。旧分区工具仍保留，端到端18轨迹逐动作独立审计每次分区结果、取证和全部费用；原预算30000A/256tick/64KiB/128块及存储不变。净收益待原生CI，非个体自主优化。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3m 验收与 B39f.3n 混合二阶运算
- [CI #48727870805](https://github.com/iFrankStudio/OCEE/actions/runs/48727870805) @bb6d1e9：原生1/1(112.66s)，紧凑选择器回归1/1(19.29s)，18轨迹原行为不变。安装9435→9445A，6次分区5487→5007A，各轨迹净少470A。四二阶正27746/27763/27815/27834A，四常规负23529/23547/23598/23618A，极端标签负23297A。最坏正二阶102步、余2166A(7.22%)，较3j少1556A。固定预算不变。
- B39f.3n @a075442：保留18轨迹及世界工具，增加4个Add Last后Xor Last目标（ordinal1/10/19/28）及2个Xor Last后Add Last目标（ordinal1/10）。独立JS预枚举确认前五标签一致、第六挑战不一致、七标签单阶零相容、八标签局部二阶唯一。记录固定并集相容数而不排除重叠；继续完整2117描述审计和原生逐动作、24输出及重放。总24轨迹，预期456正确、5拒绝，待CI。反向组合ordinal19/28在第六挑战恰与旧规则一致，现门控无法触发恢复，尚未原生执行，需独立假阴性诊断。不能宣称覆盖所有混合组合。预算、查询及最大深度不变。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — 混合二阶验收、分区预解码负收益与挑战假阴性诊断
- [CI #48732877013](https://github.com/iFrankStudio/OCEE/actions/runs/48732877013) @a075442：原生1/1(265.29s)，紧凑选择器回归1/1(31.42s)。24轨迹、456正确0错、5拒绝、精确重放。新增Add→Xor四正例27749/27766/27814/27837A，Xor→Add两正例27742/27763A，均102步、24正确，完整2117描述各唯一[0,0,1]且416检查输入预测签名正确，原固定并集零相容。
- 并行推进的分区预解码 @12f05ee、@178cfcf 已通过 [CI #48732927236](https://github.com/iFrankStudio/OCEE/actions/runs/48732927236)（原生262.08s、回归31.38s），但分区费5007A不变，安装9445→9452A，每条轨迹净多7A，不构成优化收益。保留代码供对照，后续宜恢复已验收的索引化分区。为避免混淆两条并行工作均称3n的命名，以下将假阴性诊断记作3o。
- B39f.3o @ddff2ba：现有24轨迹之外增加mode8两个Xor Last→Add Last反证假阴性场景(ordinal19/28)。真实目标在前六观测与旧规则相同，原活动根预期发布旧规则、不触发恢复；后24输出按独立真函数统计正确/错误，JS预枚举两组各24错。严格核验实际输出等于旧解释器预测，精确重放、真实费用、发布对象与控制流；将两条诊断单列为预期失败行为，不能因测试绿而计为恢复成功。共26轨迹，预期原456正确、额外48错、5拒绝、2错误规则发布。此为揭露门控缺陷而非修复，待原生CI。固定预算、真实请求响应、宿主审计不变；本轮未增加探测次数或授予环境答案。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3o 假阴性原生确认与 B39f.3p 探测干预
- [CI #48738141252](https://github.com/iFrankStudio/OCEE/actions/runs/48738141252) @ddff2ba：原生1/1(213.73s)、紧凑选择器回归1/1(23.30s)。26轨迹中原24保持成功/正确拒绝，新增ordinal19/28均错误发布旧规则、未触发恢复、24/24错误输出（合计48错），20429/20452A，精确重放。六证据全空间相容分别28/10描述、有限签名13/4、正确签名描述各1。CI通过仅代表预期缺陷复现，不代表适应成功。
- B39f.3p @bc8250b：恢复3m索引分区（预解码无净收益），原26轨迹作为未干预对照，再增4条干预轨迹（ordinal19/28×原规则有效/反向混合目标）。仅将第六查询由实际第五输入交换[0,3]改成交换后第二字节加2[0,5]，第七仍追加首字节，得到[0,5,0]，第八仍[1]。宿主独立预枚举两假阴性目标在新第六证据与旧规则不符、七证据零单阶、八证据局部二阶唯一；原规则有效对照应保持发布和24正确。其余学习、回收、预算、真实请求和付费响应不变。共30轨迹，预计原456正确/48错/5拒绝，加干预96正确，实际待CI。此为针对已知失败的单一替代探测因果干预，非通用修复、非盲测、自主探测策略仍未实现；预枚举表明[0,5]对ordinal1/10反向混合可能漏检，故不能替换全局门控或宣称普适，后续需基于相容候选主动选取反证或保守延迟发布。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3p 验收、3q 覆盖分析与 3r 付费评分原语
- [CI #48756760135](https://github.com/iFrankStudio/OCEE/actions/runs/48756760135) @bc8250b：原生1/1(286.16s)，紧凑选择器回归1/1(26.99s)。原26轨迹保留48错误输出和2错误发布的缺陷对照；替代挑战4轨迹全部精确重放，旧规则有效对照20428/20451A，两个假阴性目标恢复27824/27845A，各24正确0错。30轨迹合计552正确、48错、5正常拒绝，2错误发布仅在原对照中。替代探测不是全局修复。
- B39f.3q @e57f19f：宿主离线覆盖脚本。有限预测签名去重后，ordinal1/10/19/28非旧预测签名数5/5/7/7；[0,3]保留0/0/3/3，[0,5]保留1/1/1/1，联合保留0/0/1/1。扩大到含三字节的探测菜单，分别[0,3]/[0,3]/[1,0,7]/[1,2,7]可消除该有限域全部非旧签名；非全域等价证明。独立JS进一步计算不依赖签名去重的72位局部编辑掩码评分，四探测菜单上原规则相容候选数（排除旧规则自身）分别[4,5,4,5]/[4,5,4,5]/[7,5,4,4]/[7,5,5,4]，最小值优先、平局按菜单顺序可选同四挑战。菜单为开发后选择，非盲测。
- B39f.3r @e9e1608：新增普通付费VM评分工具，输入旧4字节描述、真实相容掩码9字节及查询字节；计算旧预测及全部8个单阶、64个二阶预测，与旧预测相等且掩码有效的位才计数；无新标签输入，不使用宿主预测签名或目标答案。孤立校准在4个ordinal上逐4菜单实际Exec，宿主独立逐位参考、费用及重放审计。此阶段相容掩码仍由宿主构造，菜单和最小值选择亦在宿主，尚未闭合活动根自主取证；测试须通过并测算成本后才能考虑集成。不增加预算，G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3r/3s 验收与 B39f.3t 紧凑评分
- [CI #48757724176](https://github.com/iFrankStudio/OCEE/actions/runs/48757724176) @e9e1608 与 [CI #48758501501](https://github.com/iFrankStudio/OCEE/actions/runs/48758501501) @c6bc160 均通过；后者handoff前缀3/3(331.37s)，紧凑选择器回归1/1(31.41s)。付费评分4条独立校准各4366A，安装1502A，四次调用2864A，工具23987B；评分及选序与冻结一致。3s活动根13433B，8条真实轨迹各29步，安装4215A，全费ordinal1/10各10984A、19/28各10992A；四有效规则一致、四反向混合目标矛盾均正确判断，真实请求、独立旧解释器复核及完整精确重放。宿主只预置旧候选、五标签、通用工具及活动根，未预置掩码、分数、选择或第六标签。活动根不发布规则、不执行恢复；菜单仍预置且经开发选择，不能称开放式自主生成探测或完整端到端恢复。
- 全生命周期资源估算：3s实际自主部分含响应约6769–6777A，另需评分工具安装1502A；若简单叠加至3p的约27845A端到端恢复预算，存在显著超限风险（并非实测集成失败，存在重复计算及可复用数据）。应先减少评分及重复筛选成本，再闭合生命周期，而非增加预算。
- B39f.3t @92d9c8d：新增紧凑评分变体，以逐行相容位图与实时预测匹配位图求交，再用256项通用字节popcount表计数；二阶匹配复用3l有界逆目标计算，保持72编辑位、原计数语义、平局规则及工具输入契约。表仅含字节置位数，无目标、标签、预测或菜单排名先验。孤立校准扩展为原/新各4轨迹、每轨迹4实际Exec，对同一输入独立逐位参考、真实安装/运行成本和精确复演，活动取证仍使用旧评分器，待CI比较净成本后再考虑替换。所有预算限制不变；工程优化非个体自主发现。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3u 增量掩码失败与 B39f.3v 证据绑定
- [CI #48767323722](https://github.com/iFrankStudio/OCEE/actions/runs/48767323722) @44134a7：主动取证增量臂在step27、此前累计10446A时InvalidCode，前缀测试2通过1失败，独立紧凑选择器回归未执行。非预算超限。@f6ab7ee 修复续体反馈参数排列：Yield隐式将反馈追加在转发参数末尾，同为Bytes的掩码/反馈错位无法由静态类型校验发现。修复[CI #48768286455](https://github.com/iFrankStudio/OCEE/actions/runs/48768286455)尚在运行，未宣称验收。
- B39f.3v @7fa7b3d：进一步保留首次五证据快照贯穿评分与请求，并在收到第六标签时逐条绑定前五规范JSON对象；旧描述及实际六证据在独立旧解释器复验期间保持，不再重新读取可变旧描述/标签对象。矛盾后沿原72位掩码仅处理第六标签，保存45字节记录=旧描述4||实际六证据SHA256原始32字节||相容掩码9。宿主独立核验记录和逐位结果，预计变更臂单/双筛各6次（不是重算前五）、标签读取2次，未变更臂保持5次筛选、不保存记录。当前只实现产生并绑定记录，尚未实现下游恢复消费及异常证据干预原生校验；必须在消费时核对描述和证据哈希，不把单纯持久化等同跨阶段复用成功。新代码待CI，预算和世界规则不变。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3v 验收与 B39f.3w 绑定知识消费
- [CI #48768286455](https://github.com/iFrankStudio/OCEE/actions/runs/48768286455) @f6ab7ee、[CI #48768822722](https://github.com/iFrankStudio/OCEE/actions/runs/48768822722) @7fa7b3d 均通过；后者前缀3/3(314.34s)、紧凑选择器回归1/1(30.01s)。3v原生8轨迹全精确重放，4有效与4矛盾正确判断；有效全费10760/10760/10768/10768A(29步)，矛盾11495/11495/11511/11507A(32步)。安装4410A、根21332B。四矛盾臂只对第六新增观测付费筛选，45字节绑定记录通过独立逐位/哈希审计；尚非下游消费。
- B39f.3w @efe6f7f：复用已验证的独立解释器、唯一二阶选择器与发布/读回/24产出子图，增加绑定记录消费根。仅在真实矛盾和记录写入成功后活动根普通CAS切换/self/active(0→1)，同actor/同世界/同预算；新根真实读取45字节记录、旧结构和六证据，比较旧描述与SHA256，要求单阶零相容、二阶唯一，依据记录选择8字节描述而非重新执行前六标签筛选。对六标签独立解释器全复验后发布、读回、24输出。独立开发枚举四反向混合目标在各自主动第六挑战后已局部唯一，故此阶段不强行索取第七/八标签，不主张一般歧义解决。原8轨迹保留，新增4正常消费和2干预轨迹（ordinal28，在生产者真实记录后/消费者读取前分别修改证据或旧描述，必须拒绝且不选择、不发布、不输出）。不允许宿主替换成功臂记录或提供答案；计入安装、切换、干预、全费和重放。原30,000A/256tick及其他限制不变，仍由宿主预装旧描述和五证据，完整三标签自主学习生命周期尚未集成。新实验待CI。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3w 验收与 B39f.3x 完整学习交接
- [CI #48770256089](https://github.com/iFrankStudio/OCEE/actions/runs/48770256089) @efe6f7f：前缀3/3(334.30s)，紧凑选择器回归1/1(31.58s)。原8取证轨迹不变；4正常消费96正确0错、全部72步、安装5629A、全费16972/16972/16990/16986A；2真实过期记录干预均无选择/发布/产出，证据修改12851A/40步、旧描述修改12786A/39步。14轨迹精确重放。初始五证据和旧描述仍为夹具，不能与完整三标签学习费用直接比较。
- B39f.3x @5901238、@519deb3：新增4个反向混合目标端到端轨迹（ordinal1/10/19/28），仅安装通用模块及三真实初始标签，不装旧描述；学习根执行原真实查询分区、第四第五请求、5次复验、写候选并CAS切换活动取证根(0→1)。取证根基于实际五证据生成72位相容性、评分、真实第六挑战、增量筛选、绑定记录，CAS切换消费根(1→2)，后者校验、唯一二阶选择、6次独立复验、发布读回、24实际输出。宿主仅按真实请求付费更新标签，审计初始学习掩码/分区/请求、结构描述、两次交接、后续证据绑定及全费；不得重置世界或预算。保留原14轨迹与其他回归。新试验预期4恢复96正确，实际预算可行性与代码待CI；只覆盖已知六证据局部唯一的反向混合目标，原规则有效完整发布、单阶及歧义分支仍未集成。安装顺序修正为学习程序存在后才激活。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3x 安装失败记录与 B39f.3y 有效旧结构完整对照
- [CI #48785587878](https://github.com/iFrankStudio/OCEE/actions/runs/48785587878) @5901238：前缀2通过1失败(202.38s)，新增完整生命周期夹具初始化时激活尚未安装的学习根，NotFound；未进入完整轨迹，不属于算力不足或语义失败。@519deb3 已先安装学习模块再激活，[CI #48785619662](https://github.com/iFrankStudio/OCEE/actions/runs/48785619662) 正在运行，尚未验收完整生命周期。
- B39f.3y @6cf35ff：完整生命周期臂增补4个有效旧结构对照(ordinal1/10/19/28)，保持原3x四失效恢复及3w十四轨迹。学习根由三标签自主形成候选，取证根真实选择并请求第六挑战；若旧解释器与反馈一致则复用已有旧规则发布、读回及24产出子图，不执行恢复交接、不产生矛盾绑定记录；若矛盾仍走原3x绑定恢复路径。对照宿主逐动作核验学习、挑战、旧描述、发布、24真值、无错误扩展、全费及重放。不将单次一致视为全域等价证明，不宣称解决固定菜单外的漏检。新矩阵共22轨迹(14旧+8完整生命周期)，待CI；同一预算、世界规则及安装限制不变。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3x/3y 完整生命周期验收与 B39f.3z 联合筛选
- [CI #48785619662](https://github.com/iFrankStudio/OCEE/actions/runs/48785619662) @519deb3：前缀3/3(328.05s)，紧凑选择器回归1/1(31.21s)。四完整反向混合轨迹从三初始标签出发，两次自主CAS交接、96正确0错、全99步精确重放，安装10315A，全费29536/29556/29616/29635A，最小余365A(1.22%)。完整生命周期仅有限语法、固定菜单和已知可辨识目标，不是开放演化。
- [CI #48786432021](https://github.com/iFrankStudio/OCEE/actions/runs/48786432021) @6cf35ff：前缀3/3(331.54s)，紧凑选择器回归1/1(31.36s)。22轨迹保持原14控制；完整8轨迹192正确0错、精确复演。有效旧规则27383/27403/27573/27596A、85步、不扩展；失效29735/29755/29815/29834A、99步、恢复成功；安装10514A，活动根25079B；最小余166A(0.55%)。因此先解决资源余量，不强行增预算或扩展任务。
- B39f.3z @37e4e51：新增联合精确筛选工具，从已验收因式分解双阶筛选派生，复用特征、旧预测和八个一阶预测，一次Exec返回单阶8位及双阶64位共9B；超界标签返回9B全零。完整生命周期活动根两处筛选链统一使用联合工具，跳过原单/双两个独立调用与重复解析、删除对应分支，完整臂只安装联合工具；前14控制仍用旧双工具。宿主核验每个真实观测的九字节位图、最终相容掩码、挑战评分、绑定记录、两次交接、发布与24输出均保持原契约。预期有效臂减少5次调用、失效臂减少6次，实际总成本与回归待CI。不增加预算、不预置候选答案；单阶恢复、多候选消歧及更广挑战生成仍未集成。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4a 稀疏活跃候选评分校准
- @e460474：从已验收评分原语复用同一输入契约和特征提取，使用9行候选掩码逐行跳过零行、非零行逐次取最低置位并清除该位，实际只预测活跃编辑候选；通用256项最低置位表无规则、标签或挑战排名。外层9行、内层每行最多8位/总72有界循环，保留全部有效位和精确旧预测一致计数、菜单及平局语义。孤立校准扩展为三种评分器×4个ordinal，真实付费调用、安装、逐位独立参考及重放；完整活动根暂不替换评分器。实际资源收益待CI，密集掩码可能成本更高，不主张普遍优化。3z联合筛选CI #48787681236尚在运行，未计入已验收成果。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.3z/4a 验收与 B39f.4b 稀疏评分集成
- [CI #48787681236](https://github.com/iFrankStudio/OCEE/actions/runs/48787681236) @37e4e51 与 [CI #48788396911](https://github.com/iFrankStudio/OCEE/actions/runs/48788396911) @e460474 均通过；后者前缀3/3(219.28s)、紧凑选择器回归1/1(20.71s)。3z完整生命周期8轨迹192正确0错、精确复演。安装10514→9739A、取证根25079→21777B；有效全费26002/26022/26191/26214A、79步；失效28237/28257/28311/28334A、92步。最坏净省1500A、余1666A(5.55%)；前14控制及历史回归保持。
- 4a三种独立评分器共12校准轨迹全通过，同样四菜单评分与选择、精确重放。原始23987B/安装1502A/四评分总4366A；紧凑19215B/安装1203A/总3495A；稀疏6237B/安装392A/总2748(ordinal1/10)或3076A(ordinal19/28)，净较紧凑省747/419A。稀疏运行费分别2356/2684A，收益包含安装减少；不保证密集候选亦获益。
- 4b @cfbc62f：仅完整生命周期8轨迹改用已校准稀疏评分器，安装时不再安装紧凑评分器，保留前14控制的紧凑工具及三种评分器独立校准，逐动作审计工具hash、真实输入及输出分数不变。新集成实际费用和重放待CI，不将孤立校准收益当作实测生命周期收益。预算30,000A/256步、存储/程序限制及候选空间不变。单阶唯一、歧义消解等分支尚未接入全生命周期，仍是有限语法演化。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4b 验收与 B39f.4c 单阶恢复/歧义拒绝
- [CI #48790716679](https://github.com/iFrankStudio/OCEE/actions/runs/48790716679) @cfbc62f：前缀3/3(357.20s)、紧凑选择器回归1/1(34.17s)。完整8轨迹192正确0错、精确重放，安装9739→8928A，有效25255/25275/25772/25795A(79步)，失效27490/27510/27892/27915A(92步)，分别净节省747/747/419/419A；最坏余2085A(6.95%)，相对3y累计净省1919A。结束集中成本优化，转回结构能力研究。
- B39f.4c @188ceb7：独立开发枚举显示四个既有prior在已选择第六挑战下，Add Last及Xor Last均各唯一单阶解且无二阶相容；Add Last→Add Last在ordinal1/10则仍与Add Last→Xor Last歧义。新增通用绑定深度选择器，输入prior4||single1||double8，单阶唯一输出6字节描述，单阶多解直接拒绝，仅单阶零解时复用唯一二阶选择。消费者按描述长度路由至独立单阶/二阶复验和发布子图。原22轨迹保持原消费者及配置；新增8个完整单阶恢复正例(四prior×Add/Xor)和2个二阶歧义拒绝对照(ordinal1/10)，从三初始标签开始，不预置目标；真实选择、复验、发布、费用、重放按原契约核验。预计32轨迹，新增192正确输出和2歧义拒绝，尚未CI确认。这里的拒绝是知识不足而不是证明语法无解，下一步才是主动消歧。新增解释器/分支有安装成本，固定30000A预算是否足够须实测，不因Gas失败放宽。仍有限语法、预设菜单、开发已知目标，非开放演化。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4c 验收与 B39f.4d 双候选分歧评分
- [CI #48798755988](https://github.com/iFrankStudio/OCEE/actions/runs/48798755988) @188ceb7：前缀3/3(330.78s)，紧凑选择器回归1/1(31.25s)。原22轨迹保持，新增8完整单阶恢复、192正确0错、93步、安装9518A，Add Last全费27650/27670/28050/28073A，Xor Last全费27650/27670/28052/28075A。两二阶歧义拒绝ordinal1/10，24167/24185A、61步、无发布与产出，均精确复演。最坏单阶余1925A(6.42%)；完整生命周期当前共16个成功正例384正确及2歧义拒绝，外加14历史控制。拒绝是有限观测下不唯一，不是语法无解。
- B39f.4d @5cdae6a、@94b5716：新增独立双候选分歧评分工具，复用稀疏评分图逐真实活跃位预测，将所有预测值XOR并独立计数；仅恰两个活跃描述时，XOR零→同值返回1，非零→分歧返回2；其他候选数量返回0（非有效双候选）。输入prior4||live9||query，无真标签或候选答案。开发独立枚举显示ordinal1/10的二阶Add→Add和Add→Xor在[0,3]预测相同，未观测[0,5]预测17/9；菜单其余输入亦有可区分者。孤立校准2轨迹使用真实六观测宿主重算掩码，逐4候选输入实际付费Exec核验预测分歧，并测试零/一/三候选无效控制、费用和重放；新文件独立注册到原CI前缀。尚未CI验收，尚未在活动根自主选第七挑战或消费真实新反馈；宿主选择只作审计。后续须将真实绑定记录、主动探测、增量筛选和复验连成闭环，考虑两个不同真实目标的对照；资源预算不变。有限菜单及双候选限定，非通用消歧或开放演化。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4d 验收与 B39f.4e 原生活跃双候选消歧
- [CI #48799954423](https://github.com/iFrankStudio/OCEE/actions/runs/48799954423) @94b5716：前缀4/4(198.57s)，紧凑选择器回归1/1(19.02s)。两孤立双候选校准分数[1,2,1,2]/[1,2,2,2]，均选[0,5]，安装449A/7151B、4评分共896A、菜单全费1345A；零/一/三候选控制各正确拒绝，共6控制，含控制全费1921A，精确重放。尚非活动取证闭环。
- B39f.4e @0f1e804、@9251793：新增独立受限pair-only消费者，由已验证绑定消费根派生，真实核对prior/六证据SHA256/单阶零位；遍历既有四查询菜单，逐条检查六已观测输入，跳过重复，按付费双候选分歧评分寻找首个新且可辨识的查询，候选数量非二或菜单耗尽则拒绝。实际请求第七反馈，绑定请求输入和完整六观测前缀，只用联合筛选器增量求交新标签，再唯一二阶选择、独立七标签复验、持久化/读回/24产出。保留原32轨迹，新增ordinal1/10 × Add→Add、Add→Xor四完整轨迹（arm8/9），预期均由自身选[0,5]并依真标签得到不同描述；不向个体供应掩码、分数、目标或答案，所有费用/原生重放审计。新增消费者是开发选择的单独pair-only实验臂，尚非自动路由所有歧义或通用多候选消歧。新原生CI、真实资源可行性待确认，预算30000A/256tick不变，不将Gas失败作语义无解。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4f 主动消歧边界干预
- 4e @9251793 的 [CI #48807153957](https://github.com/iFrankStudio/OCEE/actions/runs/48807153957) 尚在运行，四条主动消歧成功轨迹未验收。
- 4f @f503a15：保留36条原轨迹，增加ordinal1两条干预控制(arm10/11)。两者均从三个真实初始标签自主学习、主动第六挑战、形成双候选绑定记录并自主选第七挑战，宿主只在真实第七请求发生后进行干预：arm10替换第七标签为0x80000000（明确为合成异常值），要求联合筛选全空、选择返回空、不复验/发布/输出；arm11修改既有第一标签同时返回正常第七标签，要求前缀绑定拒绝，不调用增量筛选或选择，无发布/输出。计入全部实际费用与确定性重放，不能将拒绝解释为一般语义无解或噪声识别。新38轨迹待CI，30,000A/256tick不变。独立pair-only模块仍为开发选定，尚未集成自动歧义路由。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4e–4h 验收与 B39f.4i 自主深度二阶路由
- CI #48807153957/@9251793 与 #48807880031/@f503a15 均在arm8 ordinal1第97步/累计29949A的生产调用因Gas失败，非语义无解；后续轨迹未执行。@eec366c、@cd0a36e采用动态零直方图（32B起、最多6次倍增至2048B），保持精确查询分区；[CI #48809140797](https://github.com/iFrankStudio/OCEE/actions/runs/48809140797) 通过。@9e4ca7e阶段费用审计，[CI #48809701548](https://github.com/iFrankStudio/OCEE/actions/runs/48809701548) 前缀4/4(334.49s)、紧凑回归1/1(31.43s)。
- 38轨迹验收：新增四完整消歧正例96正确0错，均99步，安装10005A，总费29393/29410/29393/29393A。新增两个第七证据干预正确拒绝：空候选24944A/66步，前缀失效24559A/64步。全部精确重放，固定30000A，无补充。完整生命周期成功20轨迹480正确，四拒绝，另14历史控制。最坏余590A(1.97%)。最坏费用归因：安装10005A、学习7165A、反证搜索5493A、生产3141A、其他及反馈3606A；成本阶段按调用前状态分类，不等于精确指令级归因。
- B39f.4i @bb255e4、@983a759：由已验收pair-only消费者派生共同二阶消费者，在核对证据绑定与单阶零位之后，VM计算9B掩码总置位数；恰一直接选择并独立复验六标签，恰二主动第七挑战、增量筛选再复验七标签，其余拒绝。两个路径共用选择、复验和发布图，证据数随续体携带，七次硬上界不变。原六pair臂(8–11)切换共同消费者，新增两条唯一二阶完整轨迹(arm12 ordinal1/28)，相同安装工具及消费者hash，核验不额外取证、真实候选唯一、24正确、全费与重放；前32轨迹保持。共40轨迹待CI，不宣称已自动处理单阶、任意多候选或开放式演化。资源预算不增，新增路由成本可能侵蚀590A余量。G0 GO/G1,G2 NO-GO。


### 2026-12-11 — B39f.4i 验收与 B39f.4j 共享深度恢复图
- [CI #48814563063](https://github.com/iFrankStudio/OCEE/actions/runs/48814563063) @983a759：前缀4/4(291.33s)，紧凑选择器回归1/1(27.13s)。共同二阶消费者的四主动消歧正例96正确0错、99步、29645/29662/29645/29645A，新增两个唯一二阶直接恢复48正确0错、93步、28107/28532A；两干预拒绝25182/24796A、66/64步。安装10182A，全精确复演，40轨迹；最坏余338A(1.13%)。同一消费者按实际掩码数量路由，而非宿主指定直接/消歧分支。
- B39f.4j @ca82def、@00d29d9：共享单/双阶解释器，以描述长度字节作为运行传输元数据（不改变持久描述），复用特征计算与第一编辑；共同消费者从单阶掩码直接解码唯一单阶描述，多单阶拒绝，单阶零位沿用二阶唯一/双候选路由；单、双阶复验与发布共图。新增同一安装配置、同一学习/取证/消费者hash六完整生命周期条件(arm13–18，ordinal1)：Add单阶、Xor单阶、二阶Add→Add主动消歧、唯一Xor→Add直接恢复、原结构保留、Add→Xor主动消歧。保留原40轨迹；新增期望144正确输出、共46轨迹。宿主审计实际掩码、选择描述、真实挑战反馈、独立参考真值与重放；尚未CI验收。固定30000A/256tick，额外传输和路由开销可能超预算；不降低产出数。仍非多候选通用消歧、非开放演化。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4j 部分结果与 B39f.4k 活跃位分区优化
- [CI #48817182259](https://github.com/iFrankStudio/OCEE/actions/runs/48817182259) @00d29d9：前40轨迹保持，统一图单阶Add/Xor两轨迹各24正确、28439A/92步、精确重放。arm15 ordinal1在完成七标签复验、发布与21正确输出后于第96步Gas失败，失败前29974A、失败调用17A、安装10329A；未执行arm16–18。前缀3/4，紧凑回归跳过。完整统一生命周期未验收，失败是资源约束，不是候选语义无解。
- 4k @9070f5b、@ee57fb1：在已验收动态直方图及规范代表掩码基础上，按7个实际掩码字节遍历，跳过零行，通过通用最低置位表解码真实存活ordinal并清除该位，仅对活跃代表预测和更新原精确直方图；7行×8位硬界、总56位，保持等价类去重、原查询语义与独立宿主逐查询核验。只对统一图六实验臂替换学习分区工具，保留前40轨迹原实现作为对照。预期减少空候选扫描成本，实际安装/执行及完整46轨迹待CI；密集掩码不保证收益。30,000A/256tick、24输出、复验、重放标准不变。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4k 完整统一生命周期验收与 B39f.4l 去冗余优化
- [CI #48825530748](https://github.com/iFrankStudio/OCEE/actions/runs/48825530748) @ee57fb1：前缀4/4（238.63s），紧凑选择器回归1/1（19.57s），native job success。原40条轨迹及新增6条统一生命周期轨迹通过；统一六臂(13–18)均ordinal1、24正确输出、精确复演，依次总费27635/27635/29753/28200/25139/29753A，步数92/92/99/93/80/99；同配置安装10461A。新增144正确0错。最坏余247A(0.823%)。固定30,000A/256tick，无资源追加，不宣称任意候选或开放式演化。
- 与4j已完成的两单阶同条件轨迹相比，安装+132A、学习阶段VM费5329→4393A（-936A）、总费28439→27635A（-804A）；4j二阶未完成，不能直接比较完整总费。此前算法层独立穷举7行×256字节=1792情况、7168次置位ordinal解码无误；此独立验证不替代VM/完整生命周期CI。
- B39f.4l @a7415b2：把最低置位256B通用表由每个活跃位解码时构造移至init，一次构造后复用slot5；删除已无读取的旧代表ordinal/offset表(slot6/7)及传输参数，删除未使用常数8。保留7行×8位硬界、原精确直方图、实际掩码、独立查询审计及其余40轨迹旧实现。新优化仍待CI，不预设Gas收益，特别注意跨块字节参数传递成本。若同46轨迹通过且有足够余量，下一阶段优先扩大统一生命周期ordinal覆盖及反证控制，暂不增加候选深度或预算。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4m 统一生命周期反证对照
- 4l @a7415b2 的 [CI #48826606155](https://github.com/iFrankStudio/OCEE/actions/runs/48826606155) 尚未完成；不预设去冗余收益。
- @03c04e7：保留46条历史轨迹，在统一安装配置下新增arm19/20（ordinal1、真实Add→Add环境），沿用实际第七挑战触发后注入空候选合成标签/修改已绑定第一标签两种因果干预。沿用既有拒绝断言、真实请求、全费用、确定性重放及无发布/无产出约束，不将合成标签称为真实环境结果。对统一双候选路径增加实际单阶零位/二阶恰二位断言，对统一直接二阶路径增加单阶零位/二阶恰一位断言。共48轨迹待CI；新试验与4l资源优化组合运行，若失败先以独立4l CI区分回归与新控制失败。固定30,000A/256tick；仍仅统一图ordinal1，后续扩展其他初始结构，不宣称开放式演化。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4l 验收与 B39f.4n 统一图初始结构扩展
- [CI #48826606155](https://github.com/iFrankStudio/OCEE/actions/runs/48826606155) @a7415b2：前缀4/4(227.07s)、紧凑回归1/1(18.55s)，46轨迹保持。统一六臂总费27305/27305/29423/27870/24809/29423A，安装10407A，步数92/92/99/93/80/99，均24正确0错且精确重放。相对4k每臂安装-54A、学习VM费-276A、总费-330A。最坏余577A(1.923%)。4m独立CI #48827047035 尚在运行。
- B39f.4n @07bdee6：在48轨迹基础上增加6条统一正例/保留轨迹：arm13/14/15/17/18各增加ordinal10，arm16增加ordinal28；选取旧分图已接受的相应环境条件，不改变任何工具、宿主真值、预算或运行路径，不给个体提供ordinal作为额外输入。两干预控制仍为ordinal1。目标54轨迹、新增144正确0错、全费及精确重放；这只是扩大已知结构覆盖，并非盲测未知规则族。可能因不同学习/取证成本超预算或候选路由断言失败；待CI，若失败根据4m独立结果区分新增条件。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4m 验收与 B39f.4o 接管前证据绑定干预
- [CI #48827047035](https://github.com/iFrankStudio/OCEE/actions/runs/48827047035) @03c04e7：前缀4/4(226.50s)、紧凑回归1/1(17.87s)，48轨迹保持通过。统一图arm19候选清空拒绝，24195A/66步；arm20第七取证后的既有证据篡改拒绝，23809A/64步。两者均不发布、不生产、精确复演；安装10407A。4n独立CI #48827570865 尚未完成。
- B39f.4o @3db9eae：在54轨迹基础上新增arm21/22 ordinal1，分别复用arm13唯一单阶、arm16唯一二阶真实环境及统一安装；核对真实六标签绑定记录和单/双阶候选数后，在生产者交接消费者后、消费者读取前以版本CAS修改第一标签（expected_version=3）。预期绑定失效直接拒绝，不进行选择、追加取证、复验、发布或产出，保持全费与精确重放。共56轨迹待CI。此为人工因果干预而非真实环境漂移；不代表任意证据污染皆可识别。若失败先核对4n独立结果与新增干预时序。固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4n 验收与 B39f.4p 真实超深度环境
- [CI #48827570865](https://github.com/iFrankStudio/OCEE/actions/runs/48827570865) @07bdee6：前缀4/4(475.11s)、紧凑回归1/1(31.15s)，54轨迹保持。新增统一六轨迹按arm13/14/15/16/17/18总费27325/27325/29440/28295/24829/29423A，各24正确0错、精确重放。arm16 ordinal28主动选择[1,2,7]而非[0,3]，其余新增轨迹为ordinal10。统一图最坏余560A(1.867%)。4o独立CI #48828367148尚未完成。
- B39f.4p @a00734f：在56轨迹基础上增加arm23 ordinal1，真实环境函数由原规则y变为y+last+last+last。前五观测末字节均为0，仍可学习原规则；第六主动挑战由宿主返回真实新函数值（无合成异常标签、无证据篡改）。对实际绑定记录核验单阶/二阶掩码均空，要求统一恢复图拒绝选择、追加取证、复验、发布、生产；全费和精确重放同旧协议，30000A/256tick。共57轨迹待CI。此实验旨在区分真实规则超出当前可表达边界与人为破坏证据，空候选仅指现有枚举域，不能推出任意程序无解。若通过，下一研究重点转向资源受限的表达深度扩展及结构生成，而非继续堆叠近似反证控制。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4o 验收与 B39f.4q 有界迭代表达
- [CI #48828367148](https://github.com/iFrankStudio/OCEE/actions/runs/48828367148) @3db9eae：前缀4/4(493.21s)、紧凑回归1/1(31.32s)，56轨迹通过；arm21/22接管前历史证据失效正确拒绝，22913/22911A、均61步、不发布、不生产、精确复演。4p独立CI #48829392816 尚未完成。
- 独立宿主算法预研：以ordinal1、六真实标签和8种基本编辑（Add/Xor × 长度/XorFold/首字节/末字节）递归生成1/2/3阶8/64/512序列；对y+3last目标，1/2阶均零存活，3阶两序列 Add(last)→Add(last)→Add(last) 与 Add(last)→Xor(last)→Add(last) 存活。未使用第七标签时不能任意发布；对[0,5]预测分别22/14，真实22可区分；[1,0,7]均30不能区分。这是宿主算法分析，不是VM自主筛选或生命周期验收。
- @87bd39e：新增独立计费工具b39_folded_depth_interpreter，复用统一解释器特征及第一编辑，其余编辑以描述长度和索引驱动的同一循环解释（最多再两次，合法长度6/8/10），不增加VM指令，不替换已验收生命周期。新前缀测试对四个描述（1、2、3阶纯Add与混合编辑）各四个输入，独立宿主真值、实际费用、精确重放。合法描述由宿主供给；非自主生成，非任意长度/非法输入验证，待CI。下一步是计费候选扩展/剪枝与主动取证，避免完整展开512候选反复执行；需要实际资源证据后才考虑并入生命周期。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4p/4q 验收与 B39f.4r 三阶增量筛选
- [CI #48829392816](https://github.com/iFrankStudio/OCEE/actions/runs/48829392816) @a00734f：前缀4/4(332.71s)、紧凑回归1/1(20.71s)，57轨迹通过。真实三阶环境arm23单/双阶集合为空，22971A/60步，不发布、不生产，精确复演。
- [CI #48830278929](https://github.com/iFrankStudio/OCEE/actions/runs/48830278929) @87bd39e：前缀5/5(444.46s)、紧凑回归1/1(27.75s)，57轨迹保持，迭代解释器3902B/安装246A。四组各4次执行全部正确、精确重放；一阶286A、二阶342A、三阶纯Add与混合编辑各390A。
- B39f.4r @c944beb：新增独立计费三阶筛选工具，输入原规则4B、活跃候选64B掩码及单条真实JSON标签。以64个二编辑前缀行生成512个三编辑位置，逐行跳过空字节，VM内按序号算术生成前两编辑并计算第三编辑的8种预测，返回与原掩码相交的64B结果；不预存完整候选描述、不接受宿主预测。合法先验与1..255字节输入下三阶预测<=1785，标签>=2048直接空掩码，比较精确。单世界先处理第六反证标签，再处理其余五标签与第七真实标签，逐步独立审计全部512位置、全费用、精确重放，预期最终唯一ordinal219。初始满掩码扫描与后续稀疏扫描的实际费用待CI。宿主仍驱动取证顺序和传递掩码，并未实现自主查询/扩深或集成生命周期；不增加预算、无外部联网。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4s 三阶候选解码及歧义边界
- 4r @c944beb 的 [CI #48914923560](https://github.com/iFrankStudio/OCEE/actions/runs/48914923560) 尚在运行，不能认定三阶筛选或费用验收通过。
- @b0d7f0a：独立计费工具b39_third_pair_selector输入prior4||mask64，按64行和活跃位顺序算术解码真实三编辑描述（10B），输出空/单描述10B/双描述20B；第三个置位立即返回独立歧义标记[3]，禁止把多候选截断为双候选。每行最多3次有界检查，aggregate192；无完整描述表。新增八个关键边界掩码：空、唯一219、实际预研双候选219/251、首尾、末行双位、同行/跨行三位和全满；独立宿主核验字节、全部计费与精确复演。隔离工具测试，宿主构造掩码，不表示真实筛选结果已接入，不执行发布。 [CI #48915443928](https://github.com/iFrankStudio/OCEE/actions/runs/48915443928) 待验收。下一步把已验收筛选、解码和折叠解释器组成真实证据驱动的主动消歧闭环，查询必须由VM决定；当前仍限定最多两候选进入消歧，不能认定一般开放式演化。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4r 资源失败与 B39f.4t 分批筛选
- [CI #48914923560](https://github.com/iFrankStudio/OCEE/actions/runs/48914923560) @c944beb：前缀5/6通过，紧凑回归因前缀失败跳过。三阶筛选在第一个真实反证样本[0,3]、512个候选、已安装437A时返回Gas，尚未获得任何三阶掩码输出。不能据此判定筛选语义错误或30,000A总预算必然不足；单调用资源上限与总成本需分开验证。4s独立CI #48915443928仍在运行。
- @312ca4a：将64前缀行一次执行改为4行/调用，输入prior4||live64||row_start1||JSON，合法起点0,4,...,60；返回只在对应四行填充的64B掩码。首样本仍覆盖全部512候选，后续跳过已全空批次；宿主按批合并实际返回值，独立校验每批及完整掩码、总费用、重放、最终唯一219，不放宽30,000A/256tick，不改世界资源规则。新分批成本及单调用是否通过均待CI；此时批次调度仍由宿主承担，尚未完成自主闭环。若仍Gas失败，进一步测量单调用计费与逆向目标共享开销。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4s 局部验收与 B39f.4u 三阶主动探针评分
- [CI #48915443928](https://github.com/iFrankStudio/OCEE/actions/runs/48915443928) @b0d7f0a：前缀6/7，旧4r筛选仍在首样本Gas失败，紧凑回归跳过。新增三阶解码器8组全部通过，安装266A；空672A，唯一715A，三组双候选各759A，同行三位131A、跨行三位761A、全满131A；累计4953A，精确复演。解码器局部验收，不等于整体CI通过。4t独立CI #48915890092 尚未完成。
- @324cabb：新增独立计费探针评分工具，输入共享合法先验的两个10B描述及1..255B真实探针，不输入标签。复用原规则与特征提取，动态计算两组三编辑链，输出1表示预测一致、2表示预测不同。用真实预研候选及五探针校准，前四预期[1,2,1,2]，独立参考真值、全费用及精确重放。宿主仍提供候选及探针；未验证非法描述、不同先验、候选自主产生或取证闭环。新工具待CI；后续根据4t费用决定是否能组成自主恢复模块，不增加世界预算。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4t 验收与 B39f.4v 紧凑分批优化
- [CI #48915890092](https://github.com/iFrankStudio/OCEE/actions/runs/48915890092) @312ca4a：前缀7/7(499.72s)、紧凑回归1/1(31.62s)，57生命周期历史轨迹保持。三阶分批筛选6981B、安装439A，七样本存活数512→16→16→16→3→3→2→1，调用数16/4/4/4/2/2/2，样本费用7936/1204/1204/1204/509/505/410A，含安装总13411A。最终唯一219，完整掩码逐批独立核验及精确复演。解决单次Gas失败，但完整生命周期尚无足够资源证据；4u CI #48916721409仍运行。
- @4bf74ab：同一四行对齐批次只传输4B本地活跃掩码（原64B）并返回4B（原64B），完整512域仍由宿主逐批遍历和合并。起点0,4,...,60保证每批共享同一第一编辑ordinal=floor(row_start/8)，将该预测移至入口一次计算，其余每行仅生成第二编辑并检验第三编辑；每行索引mod4映射局部掩码。维持原证据、参考真值、30,000A/256tick、完整覆盖与重放。合法对齐起点仍是调用契约，尚未验证非法输入；预计降低重复运算及传输，实际费用/语义待CI。未修改已验收生命周期，宿主仍调度批次。下一步视实测成本继续压缩首条筛选，再集成自主驱动。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4w 逆向后缀共享与证据顺序分析
- 4u [CI #48916721409](https://github.com/iFrankStudio/OCEE/actions/runs/48916721409)、4v [CI #48917237223](https://github.com/iFrankStudio/OCEE/actions/runs/48917237223) 尚在运行，不预设实际费用收益。
- @ea5ecc1：在4v紧凑分批基础上，入口按当前真实标签和四个运行时特征计算8个末编辑逆向目标。Add使用(label-feature)&2047，Xor使用label^feature；合法先验及1..255B输入保证三阶预测<=1785，标签>=2048仍返回空。每个二阶前缀预测与逆向目标直接比较，省去每行重复读取特征和执行第三编辑；8个逆向目标随块参数传递。仍覆盖完整512位置，同一7标签、同一顺序、逐批独立审计和30,000A/256tick预算。实际计费及验证待CI，4v独立结果用于区分改动影响。
- 独立宿主算法分析：固定原六标签+第七标签，原筛选顺序的非空批次调用数34；若首反证[0,3]后先核验[3,0]再核验其余既有证据，可减少到30次，并更早收敛至双候选。此为针对当前样本的事后顺序分析，不是已验收的通用查询策略。暂不改执行顺序，以隔离逆向共享成本收益；后续应使用不依赖目标真值的通用证据排序并独立验证。尚非自主扩深，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4u/4v 验收与 B39f.4x 自主探针请求
- [CI #48916721409](https://github.com/iFrankStudio/OCEE/actions/runs/48916721409) @324cabb：前缀8/8(497.72s)、紧凑回归1/1(31.24s)，探针评分5次[1,2,1,2,2]正确，工具4458B、安装281A、执行647A、合计928A，精确复演。
- [CI #48917237223](https://github.com/iFrankStudio/OCEE/actions/runs/48917237223) @4bf74ab：前缀8/8(416.80s)、紧凑回归1/1(26.51s)，紧凑四行批次筛选6821B、安装429A，候选收敛及34次调用不变，七样本费用7312/1152/1152/1152/496/492/410A，总12595A，较4t节省816A(6.08%)；首样本节省624A。57历史轨迹保持、全掩码精确审计和重放。4w独立CI #48917476775仍在运行。
- @f22a800：新增隔离自主探针根b39_third_probe_root；从/self/b39-third-mask读取prior4||mask64，调用三阶解码器，仅20B双候选继续；读六标签，依次检查四个既有菜单输入的证据新鲜性，调用评分工具，仅预测不同才由个体写真实查询请求B39_EXPANSION_QUERY，其他情况继续或拒绝。实验正臂以宿主独立六标签筛选得到真实双候选掩码，要求跳过已有[0,3]并自主选[0,5]；负臂人工增加第三候选位，要求无评分及请求。两臂均核验实际动作、预算30,000A/256tick、重放及无规则发布。宿主仍供给掩码和证据，未绑定证据哈希、未接收第七反馈、未自主驱动批筛选，不是完整恢复闭环。新代码待CI；后续需加入证据绑定、真实反馈验证与唯一候选确认，并依据资源结果决定与完整生命周期集成。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4w 验收与 B39f.4y 第七反馈绑定
- [CI #48917476775](https://github.com/iFrankStudio/OCEE/actions/runs/48917476775) @ea5ecc1：前缀8/8(494.96s)、紧凑回归1/1(31.22s)。逆向后缀工具7338B/安装461A，七样本费用5984/1012/1012/1012/450/446/388A，总10765A，较4v节省1830A(14.53%)、较4t节省2646A(19.73%)；34次调用及完整掩码收敛不变，精确重放。4x CI #48918076508尚未结束。
- @41231eb：由4x根派生独立反馈根，保留双候选、六标签及实际查询；在查询写入成功后读回反馈，核对第七输入与真实请求、前六标签逐项一致。调用已验收折叠解释器计算两个描述对第七输入的预测，恰一匹配才暂存10B描述||32B新证据SHA256至/self/b39-third-staged，不发布或生产。新增四臂：真实反馈、合成无匹配标签、既有证据变动、三候选拒绝；宿主只在查询发生后按CAS写反馈，审计实际动作、唯一暂存、全部费用和重放。仍由宿主初始化掩码，未绑定其生成证据、未完成七标签独立全量复验或发布；第七输入/前缀校验不等于任意格式/长度防御。新工具待[CI #48918681979](https://github.com/iFrankStudio/OCEE/actions/runs/48918681979)，预算固定30,000A/256tick。若通过，下一步为候选全量复验与发布，再自主生成掩码。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4x/4y 验收与 B39f.4z 全量复验及发布
- [CI #48918076508](https://github.com/iFrankStudio/OCEE/actions/runs/48918076508) @f22a800：前缀9/9(449.79s)、紧凑回归1/1(27.78s)，真实双候选自主请求[0,5]，2480A/12步；三候选拒绝1660A/9步；安装1148A，精确复演。
- [CI #48918681979](https://github.com/iFrankStudio/OCEE/actions/runs/48918681979) @41231eb：前缀10/10(417.07s)、紧凑回归1/1(26.93s)，四臂安装1823A，总3766/3716/3440/2335A，18/17/15/10步。真实反馈唯一暂存，其余无匹配/历史变动/多候选拒绝，均不发布，精确重放。
- @f359efd、@ebd87fd：独立文件b39_third_publication.rs，派生已验收反馈根，暂存后重新读取42B描述及证据哈希记录、读取实际七标签并校验SHA256，再复用已验收的七次复验/发布/重读/24产出子图，解释器调用加10B长度元数据。新增三臂：真实环境正例；暂存后修改历史证据（哈希拒绝）；宿主提供与历史标签不一致的双候选掩码（第七反馈可暂存、全量复验拒绝）。审计实际动作、全部费用、独立真值、精确重放，30,000A/256tick不变。尚待CI，不宣称发布成功；掩码仍由宿主提供，非自主扩深生命周期。若通过，下一步将筛选批次循环迁入VM，首先进行隔离生成掩码实验，再评估完整生命周期资源可行性。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.4z 验收与 B39f.5a 自主批次筛选
- [CI #48920045079](https://github.com/iFrankStudio/OCEE/actions/runs/48920045079) @ebd87fd：前缀11/11(327.15s)、紧凑回归1/1(20.35s)。三阶发布正臂7复验、24正确输出、9712A/53步；暂存后证据变动0复验、4325A/21步；历史标签与宿主掩码不符1复验失败、4472A/21步。后两臂均不发布不生产，安装2282A，精确复演。初始掩码仍为宿主提供。
- @8c96bc7、@827046e：新增独立b39_third_screening.rs及native测试入口。只安装原规则4B、六条真实标签及计费筛选工具/自主根，不安装掩码、候选、目标或调度结果。根内创建512位全活掩码，按既有固定证据次序[5,0,1,2,3,4]，六轮×16批有界循环，读4B局部掩码，跳过空批，调用4w工具并校验返回4B，按序拼接新64B掩码；最终写入100B记录prior4||mask64||SHA256(labels)至/self/b39-third-bound-mask。宿主仅审计全部32次预期调用、掩码及记录字节、预算30,000A/256tick、精确重放；预期存活219/251，不发布结构。本轮待CI，尚未验证自主循环实际费用、证据绑定消费者或整个生命周期。固定证据顺序为已定义实验契约，不代表自主排序。下一步若通过则让4z消费者直接读取并校验该绑定记录，连接自主筛选与取证复验发布。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5a 验收与 B39f.5b 自主三阶恢复闭环
- [CI #48922213159](https://github.com/iFrankStudio/OCEE/actions/runs/48922213159) @827046e：前缀12/12(504.37s)、紧凑回归1/1(31.32s)。自主批次筛选32次，512候选收敛至219/251，100B证据绑定记录正确，安装937A、总14186A、41步、根7225B、精确重放。仅给定先验及六证据，未安装掩码。
- @b83151c、@79c2766：新增b39_third_recovery.rs，将已验收筛选和发布图组合于同一active root；保留内部100B记录写入，重读后校验实际原规则及六证据SHA256，才解码双候选、检查探针新鲜性并自主请求、读取第七反馈、暂存、七次复验、发布并24次生产。新增真实正例和筛选记录写入后、解码前历史证据变更的因果拒绝臂。只安装原规则、六标签及工具/根，不安装掩码或候选；宿主独立审计32次真实筛选调用、绑定记录、实际反馈、全部费用及精确重放。固定30,000A/256tick；待[CI #48924172163](https://github.com/iFrankStudio/OCEE/actions/runs/48924172163)，组合根字节、块数、总费用和实际行为尚待验收。该隔离闭环从已学先验和六证据开始，尚未由完整生命周期自主选择扩深；双候选门、固定编辑原语和深度3仍有限。下一步若通过，研究跨阶段资源整合以及依据真实单/双阶空集合触发三阶，而非直接安装三阶根。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5c 低阶候选耗尽驱动扩深
- 5b [CI #48924172163](https://github.com/iFrankStudio/OCEE/actions/runs/48924172163) 尚在运行，不预设组合闭环验收结果。
- @a933fea、@ac59ca5：新建独立b39_third_gate.rs及native入口，从同一原规则、同一六标签快照开始，用已验收joint filter逐条计算1/2阶9B掩码并取交集。只有9B全部为零才进入已验收三阶筛选根的samples循环，沿用同一快照，不重新读取证据；非空返回0表示延后由低阶恢复处理，不声称已完成低阶恢复。新增三种同安装条件：y+last（唯一单阶）、y+2last（双候选二阶）、y+3last（低阶全空）；前两者禁止调用三阶工具或写三阶记录，第三者要求自主调用32批并生成绑定记录。宿主仅独立审计真实掩码、调用、记录、全费及精确重放。保持30,000A/256tick；未直接接入完整恢复根，实际费用和行为待CI。若通过，下一步优先复用完整生命周期已有低阶掩码/证据绑定，避免重复筛选；不能把低阶歧义解释成表达域耗尽。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5b/5c 验收与 B39f.5d 扩深决策至恢复闭环
- [CI #48924172163](https://github.com/iFrankStudio/OCEE/actions/runs/48924172163) @79c2766：前缀13/13(434.93s)、紧凑回归1/1(26.79s)。自主三阶组合正臂32次筛选、7次复验、24正确输出、24011A/90步，余5989A(19.963%)；筛选记录写入后历史证据变更臂32次筛选、拒绝解码及发布、16648A/48步。安装3277A，精确复演。先验和六证据仍为起始输入；没有宿主候选掩码或目标结构输入。
- [CI #48924862194](https://github.com/iFrankStudio/OCEE/actions/runs/48924862194) @ac59ca5：前缀14/14(335.14s)、紧凑回归1/1(20.56s)。统一低阶耗尽门三臂：唯一单阶1/0存活、5622A/15步；二阶双候选0/2、5623A/15步；低阶全空0/0触发32次三阶筛选、18822A/48步。安装2150A，精确复演。低阶非空臂不扩深、不声称恢复成功。
- @bbe91ca、@842b8ae：新增b39_gated_third_recovery.rs及原生测试入口，复用5c真实低阶候选筛选与5b三阶恢复根，在同一证据快照/同一active root组合。四条实验轨迹：单阶非空、二阶歧义均延后低阶处理；真实三阶环境低阶耗尽后自主搜索、取证、7次复验及24次产出；三阶筛选记录写入后证据变更拒绝。独立宿主审计每次实际低/高阶筛选调用、绑定记录、探针、发布及资源/重放。固定30,000A/256tick。组合执行成本和正确性待CI；非空低阶目前仅返回0并停止，尚未接入真实低阶恢复/从原始学习开始的完整统一生命周期，也未支持任意深度。下一步优先根据实测资源结果复用已有低阶证据记录、整合统一生命周期，而非直接放大预算。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5d 验收与 B39f.5e 反证优先、空集短路
- [CI #48926348606](https://github.com/iFrankStudio/OCEE/actions/runs/48926348606) @842b8ae：前缀15/15(290.74s)、紧凑回归1/1(18.08s)。同一组合根安装4490A，单阶非空/二阶歧义均6次低阶筛选、零三阶调用、7962/7963A、18步；三阶正例6次低阶+32次三阶筛选、7次复验、24正确输出、28647A/97步，余1353A(4.51%)；三阶证据失效臂21284A/55步，拒绝解码、发布及产出。全部精确复演。仍从已学原规则和六证据起步，低阶非空仅延后处理。
- 独立宿主枚举表明，当前真实三阶环境第六反证[0,3]单独使全部72个低阶候选为空，单/双阶环境该样本仍有12/8个候选，六标签交集分别为1/2个。数学依据：空集合继续与任意候选集合求交仍为空，因此反证优先及空集短路不改变最终集合；非空则必须处理完整六标签。
- @fbaec78：只在5d组合根调整低阶标签顺序为[5,0,1,2,3,4]，每次真实交集后检查9B全零，立即触发三阶；独立5c基线保留。三阶仍完整筛选六条标签、主动第七取证、七次复验及24产出，预算30,000A/256tick不变。宿主参考按新顺序计算实际预期调用，三阶两臂预期6→1次低阶调用，低阶非空两臂保持6次，逐调用审计。实际资源收益及组合行为待CI，不宣称通用排序收益或完整自主学习。后续优先利用已绑定低阶证据复用结果并接入现有统一生命周期。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5e 验收与 B39f.5f 主动反证记录驱动三阶恢复
- [CI #48927481795](https://github.com/iFrankStudio/OCEE/actions/runs/48927481795) @fbaec78：前缀15/15(306.89s)、紧凑回归1/1(18.85s)，组合根安装4506A，单阶/二阶非空仍6次低阶调用、8014/8015A/18步；三阶两臂低阶6→1次，正例32次三阶筛选、7复验、24正确输出、25815A/92步，较5d节省2832A(9.89%)，余4185A(13.95%)；证据失效臂18452A/50步，拒绝发布。全轨迹精确复演。
- @b1bbc86、@650ecc6：新建b39_challenge_third.rs并接入native测试。复用已验收主动反证根从已学先验+五标签开始，自主生成低阶掩码、选择第六探针、获取反馈、更新9B交集并写45B记录 prior4||SHA256(six)||mask9，自主CAS切换至三阶恢复消费者。消费者重新核验记录长度、实际先验、六标签哈希、掩码全零，仅空集触发完整三阶恢复，非空延后低阶处理。新实验三臂：真实三阶、二阶非空、切换后历史证据失效。宿主不提供候选掩码、目标或查询选择，仅按真实请求反馈并审计动作。维持30,000A/256tick，正例要求32次三阶筛选、7次复验、24正确输出、全部费用及精确复演。实际组合资源可行性尚待CI，新增主动反证与根安装可能使预算超限；目前仍未从初始三标签自主学习开始，低阶非空尚未接入既有统一恢复分支。下一步按CI定位成本瓶颈，复用真实低阶记录接入完整学习生命周期，不放宽预算。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5f 资源失败与 B39f.5g 八行批次试验
- [CI #48931326039](https://github.com/iFrankStudio/OCEE/actions/runs/48931326039) @650ecc6：前缀15/16，紧凑回归未运行。5f真实三阶正臂已完成自主主动反证、切换、32次三阶筛选、复验和发布，5次产出经独立真值核验；第94步Gas失败，失败前29978A、余22A。未完成24次产出及末态重放验收，后续两对照臂未执行。失败是实际资源边界，不得报告完整生命周期成功。
- @b27a634：仅在5f挑战至三阶路径派生八行工具及调度，每批覆盖同一第一编辑的8个二阶前缀，输入prior4||mask8||row_start1||JSON，输出8B；内循环8次，完整64行仍覆盖。证据次序从[5,0,1,2,3,4]改为最近两条优先[5,4,0,1,2,3]，六条均处理。独立宿主枚举当前样本：四行旧序32批、四行新序28批、八行旧序16批、八行新序14批；新序16→2→2→2→2→2候选。实际工具单次Gas是否允许八行、总预算是否足够24次产出，均待CI，不将调用数收益直接等同Gas收益。顺序是固定实验策略，不是自主证据排序；两项改动组合，不能单独归因费用。原四行工具及已验收5a–5e实验保留，预算仍30000A/256tick。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5h 固定三阶执行器成本对照
- 5g [CI #48933329917](https://github.com/iFrankStudio/OCEE/actions/runs/48933329917) @b27a634：前缀测试步骤已成功，紧凑回归仍在运行；job日志暂不可取（404），不能登记具体费用或完整CI通过。保留原5g独立验收。
- @7bb2a90：在b39_challenge_third.rs新增固定三阶解释器，复用原规则和运行时特征提取，要求10B长度标记，静态展开第2/3编辑控制流、去除两轮计数及深度比较；Add/Xor与特征仍由真实描述动态选择，未硬编码赢家。新增单个计费对照测试：同一24个生产输入，交替合法混合Add/Xor三编辑链，对比已验收折叠解释器与固定深度解释器的安装/执行/总成本、独立参考输出及精确重放。两者独立世界均30000A/256tick；不修改5g生命周期工具或验收输出要求。新代码待CI；定长工具仅支持合法10B描述，非通用任意深度解释器，后续若实测有益才考虑接入。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5g/5h 验收与 B39f.5i 批次优先筛选
- [CI #48933329917](https://github.com/iFrankStudio/OCEE/actions/runs/48933329917) @b27a634：前缀16/16(510.20s)、紧凑回归1/1(30.98s)，主动反证+三阶恢复正臂6次低阶、14次三阶、24正确输出、29226A/95步，余774A(2.58%)；二阶非空12800A/34步、证据失效12803A/35步，均拒绝扩深或恢复；安装6250A，全部精确复演。5f资源失败得到修复，但初始学习尚未接入。
- [CI #48934182699](https://github.com/iFrankStudio/OCEE/actions/runs/48934182699) @7bb2a90：前缀17/17(511.98s)、紧凑回归1/1(30.79s)，固定三阶解释器24次混合链执行全部正确。折叠/定长分别安装246/250A，执行2556/2364A，合计2802/2614A，工具3902/3959B，定长执行节省192A(7.51%)、总计节省188A(6.71%)，精确复演。
- @9e616ae：仅在主动反证至三阶恢复路径将循环转置为8批外循环×每批6证据内循环，局部8B掩码全零立即结束该批，其余完整求交，每批只拼接一次至64B全掩码。仍按[5,4,0,1,2,3]证据次序、14次真实筛选调用，独立宿主参考额外核对512位置与全六标签合取等价。同步将经独立验收的定长解释器接入第七反馈验证、全量复验与生产。固定30,000A/256tick，保持三臂、24正确输出、证据绑定和精确重放要求。实际合并收益和组合执行尚待CI；两项变更同步，不单独归因；没有自主决定证据顺序、初始学习或低阶非空恢复接入。下一步根据实测余量优先解决学习阶段的成本并复用实际已有知识记录。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5j 稀疏增量低阶筛选成本对照
- 5i [CI #48935917836](https://github.com/iFrankStudio/OCEE/actions/runs/48935917836) 仍在运行，未取得批次转置及定长解释器组合实测结果。保留5g已验收的29226A/95步、24正确产出基线。
- @d209747：新增独立稀疏增量联合低阶筛选工具，输入prior4||live9||JSON example，输出逐行交集live9。运行时计算逆向目标，一次共享；行0表示单编辑，行1..8表示双编辑前缀；只对非空行计算预测并与原活跃位求交，零行保持零。高标签>=2048仍返回全空。完整72位置的语义保持，未修改现有生命周期使用的dense工具或证据顺序。
- 新增单一计费对照实验，在同一先验、六证据、三个目标深度上比较旧dense+宿主交集（宿主交集成本未计入旧工具账本）与新sparse工具内部交集；每条真实输出与独立枚举掩码核对，逐次费用、安装费用、完整重放及最终1/2/0存活必须一致。每个独立世界预算30000A/256tick。尚待CI，尤其首轮九行全活可能触及单次Gas上限；稀疏收益不能预设，且需另验自主根集成才能确认总生命周期节省。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5i 验收与 B39f.5k 阶段资源账本
- [CI #48935917836](https://github.com/iFrankStudio/OCEE/actions/runs/48935917836) @9e616ae：前缀17/17(500.18s)、紧凑回归1/1(29.83s)。主动反证至三阶恢复三臂安装6199A，正例6次低阶+14次三阶、24正确产出、28456A/95步，较5g节省770A(2.63%)、余1544A(5.15%)；二阶非空12749A/34步、失效证据12752A/35步，均正确拒绝且精确复演。两项优化组合收益，不单独归因。
- 同一CI的历史完整生命周期arm23（先验ordinal1、真实三阶但旧语法拒绝）安装10407A、环境反馈33A、自主12531A，合计22971A；学习阶段23个自主tick、4117A动作+1816A VM=5933A。现有三阶闭环仅余1544A，单纯增加同等学习阶段（不含额外安装、环境反馈及可复用成本）尚差4389A。这是资源规划对照而非新生命周期实测；两套安装不同，不能直接相加作为实际费用。
- @daf8ed0：在现有三臂实验内增加非侵入动作阶段账本，不新增测试或改变个体程序。按实际动作分类低阶筛选、主动评分、先验复验、高阶筛选、解码、消歧、候选复验、全量复验、生产、读写、切换和内部执行；各tick记录动作费及VM费，另计安装与宿主反馈/干预，强制三部分总和等于总费用。所有旧断言和30000A/256tick不变，待CI实测。5j [CI #48936563690](https://github.com/iFrankStudio/OCEE/actions/runs/48936563690) 仍在运行，尚未确认稀疏低阶工具收益。下一步依据逐阶段账本选择最大成本项，优先复用学习阶段的真实存活记录及优化重复计算；未接入初始学习、未改变世界规则。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5j 验收与 B39f.5l 高位标志打包
- [CI #48936563690](https://github.com/iFrankStudio/OCEE/actions/runs/48936563690) @d209747：前缀18/18(512.67s)、紧凑回归1/1(30.90s)。三种深度下稀疏/密集工具的逐证据交集及最终1/2/0候选一致，精确复演。密集工具14887B、安装933A、六证据总3575/3576/3576A；稀疏7827B、安装492A、总3840/3841/3841A，三臂均增加265A。稀疏体积减少47.42%，但本工具级对照未计密集方案宿主交集开销，不能直接推导根集成后费用；暂不接入生命周期。
- 5k [CI #48936949226](https://github.com/iFrankStudio/OCEE/actions/runs/48936949226) 本轮查询尚运行，未取得阶段账本结果。
- @5d139f2：新增独立密集打包联合筛选器。合法预测/逆向目标均小于2048，令d=a XOR z，则(d-1)的第24..31位全1当且仅当d=0，否则全0。为八个候选分别取不同高位，累加无进位重叠，最后一次除以2^24获得8位掩码。保持9行72候选完整匹配，原标签上界拒绝行为不变；替代逐标志除法及反复倍增打包。复用已有三深度工具成本对照实验，新增packed第三比较臂，保持逐样本独立枚举、预算及重放断言，不另增测试函数。新工具待CI，不预设实际资源收益，不改变现有生命周期；若验证有益，再将相同打包思路扩展至三阶工具并按阶段账本确定集成方案。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5k/5l 验收与 B39f.5m 联合高位打包集成
- [CI #48936949226](https://github.com/iFrankStudio/OCEE/actions/runs/48936949226) @daf8ed0：前缀18/18(512.28s)、紧凑回归1/1(30.91s)。三臂阶段账本严格平衡。正例总28456A=安装6199+环境反馈28+自主22229；三阶筛选8421(动作7246+VM1175)、生产4027(2364+1663)、低阶筛选3252(2643+609)、主动评分2664(2356+308)。三阶筛选和安装合计14620A(51.38%)，优先优化；账本不改变运行时。历史学习增量成本仍需进一步压缩或复用。
- [CI #48937705850](https://github.com/iFrankStudio/OCEE/actions/runs/48937705850) @5d139f2：前缀18/18(363.89s)、紧凑回归1/1(22.31s)。packed工具13375B、安装838A、六次筛选总3210/3211/3211A；密集3575/3576/3576A，稀疏3840/3841/3841A。每臂较密集节省365A(约10.21%)，逐掩码精确核对及重放通过。
- @4d4dc41：仅在主动反证至三阶恢复组合实验中接入已验收packed联合低阶工具；新增packed八行三阶工具，沿用原候选预测及逆向目标，把8个高位权重和最终除数提至入口并沿循环上下文传递，替换每行逐标志除法及反复倍增打包。保持全部512位置、原14次筛选、七证据、24次生产、三臂干预及账本断言，原4/8行工具保留。待CI，新增上下文成本可能抵消算术节省，不能预设实测收益；两项更改同时集成，账本可分阶段定位影响。30,000A/256tick不变，初始学习及低阶非空恢复未接入。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5m 验收与 B39f.5n 观察局部等价前缀共享
- [CI #48938882499](https://github.com/iFrankStudio/OCEE/actions/runs/48938882499) @4d4dc41：前缀18/18(428.48s)、紧凑回归1/1(26.46s)。三臂精确复演，正例27810A/95步、24正确产出，余2190A(7.30%)；低阶非空12457A/34步、证据失效12460A/35步。相较5i，安装6199→6177A、低阶筛选3252→2982A、三阶8421→8067A，总节省646A(2.27%)。
- @eca6e7c：首条反证的真实先验与特征决定8个第一编辑预测值，新增计费工具计算最早相等前缀的8B代表映射（行偏移0..56），不使用目标结构或预设分组。每个代表组以全活8B掩码执行一次真实三阶筛选，其他等值前缀仅复制该观察下对应掩码；其余五证据仍各批次独立筛选，空批短路，保留512个原描述身份。宿主独立核对动态分组、调用输入及掩码、完整512位最终合取和全部旧断言；当前样本预期首条反证8→4次筛选，全部14→10次，另加一次分组调用。仅复用观察局部计算，不宣称全局语义等价；新增工具安装和调度开销待CI，不预设净收益。预算30000A/256tick、24正确产出、七证据复验及三臂不变。初始学习尚未接入，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5o 高位打包主动反证评分对照
- 5n [CI #48942113682](https://github.com/iFrankStudio/OCEE/actions/runs/48942113682) 仍在运行；动态前缀分组尚未取得整体资源收益与重放验收。当前冻结可用基线仍为5m的27810A/95步、24正确产出。
- @f93a019：主动反证评分在5m账本中占2664A，新增b39_highbit_prior_agreement_tool，复用已验收高位掩码打包与逆向目标；按9行完整覆盖72个候选位，分别与真实活跃掩码求交，再查字节popcount求先验一致候选数量。不使用真实反馈标签、不改变评分语义、探针选择或输入协议。保留旧直接/打包/稀疏评分器，复用现有四先验×四探针成本对照，加入variant3，要求逐评分、选中探针、全费用及确定性重放一致；未新增测试函数。新工具尚待CI，未接入正式生命周期，体积和执行成本净收益待测。继续保持30000A/256tick，不将局部优化等同于开放式演化。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5n 组合校验失败、5o 局部验收与 B39f.5p 初始学习解码优化
- [CI #48942113682](https://github.com/iFrankStudio/OCEE/actions/runs/48942113682) @eca6e7c 与 [CI #48942377102](https://github.com/iFrankStudio/OCEE/actions/runs/48942377102) @f93a019 均为前缀17/18，紧凑回归跳过。共同失败点为5n组合根p.validate() InvalidProgram("duplicate block id")，未进入动态分组实际执行；根内新增first_ok与原反馈图first_ok重名。@48101a4 将新增首观察筛选相关块及对应控制流边统一加prefix_screen_命名空间，保持算法和验收不变，待新CI，不报告5n资源收益。
- 5o新增variant3四个先验、每个四探针均独立验证成功，评分/选中探针与variant2相同，安装935A、14927B、四次总2691A（旧稀疏安装392A、6237B、总2748/2748/3076/3076A）。新方案在这四组成本对照中分别节省57/57/385/385A；由于整个CI仍有上述5n错误，只登记评分工具局部验收，未接入完整生命周期。
- @e93c4be：新增b39_decoded_live_partition_tool，复用live-only canonical分区评分器，将54个原始语法序号的四个静态字段存入216B表并在入口载入，遍历实际存活代表位时直接解码，保留动态直方图和精确最大桶语义；没有缓存预测或目标。新增单个计费对照测试，四先验、三种已观测前缀（3/4/5条）、七探针含长输入，分别21次评分；以宿主独立代表集合和预测桶验证每次结果、全费用与确定性重放。未改变原学习根或安装，实际资源收益待CI，若表传递抵消收益则保留原live-only工具。已验收完整恢复基线仍为5m的27810A/95步，初始学习尚未接入，固定30000A/256tick。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5p 局部验收与 B39f.5q 共享低阶筛选评分核心
- [CI #48942899394](https://github.com/iFrankStudio/OCEE/actions/runs/48942899394) @e93c4be：前缀18/19，紧凑回归未执行；失败仍为当时尚未修复的5n重复块ID。5p独立分区评分对照四先验全部通过，21次/臂结果和重放一致；live工具10337B、安装649A、执行9272A、总9921A；decoded_live工具11064B、安装694A、执行9538A、总10232A。每臂新增311A（3.13%），因此不接入正式学习根。
- 5n修复 [CI #48942959987](https://github.com/iFrankStudio/OCEE/actions/runs/48942959987) @48101a4 查询时仍运行，未确认修复后的动态分组表现。
- @d0c7750 / @984f12f：新增独立文件b39_shared_joint_score.rs并注册。将已验收packed低阶联合匹配核心同时用于监督筛选和无标签先验一致评分；模式0输入prior4||JSON，输出9B候选掩码；模式1输入prior4||live9||raw query，以真实先验预测作为比较目标，将公共匹配掩码与存活掩码逐行求交、popcount累计，输出1B评分。仅解析与结果规约不同，公共72候选计算代码只安装一次；未将真实反馈提供给评分模式，未缓存目标或探针排名。独立对照四先验，每臂六次筛选、四次评分，比较现有packed筛选+稀疏评分两工具与共享工具的安装/执行/总费用及代码体积；宿主参考核对每次真实输出和完整重放。新ABI尚未接入自主根，实际收益及单次Gas上限待CI，不预设合并一定节省。已验收基线仍为5m的27810A/95步、24正确产出；固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5n 修复后验收与 B39f.5r 初始学习至三阶恢复完整预算测量
- [CI #48942959987](https://github.com/iFrankStudio/OCEE/actions/runs/48942959987) @48101a4：前缀19/19(518.47s)、紧凑回归1/1(31.49s)均通过。5n正例动态分组1次、三阶筛选10次、24正确产出、26250A/93步、余3750A(12.5%)，较5m 27810A净节省1560A(5.61%)。安装6177→7015A，三阶筛选8067→5290A，分组314A；两拒绝对照13295A/35步、13298A/36步，均精确复演。首次观察局部等价共享已成立，未宣称全局等价。
- 5q共享低阶筛选评分核心 [CI #48943631341](https://github.com/iFrankStudio/OCEE/actions/runs/48943631341) 本轮首次查询仍运行，未接入。
- @4c7393e：在现有三臂自主挑战/三阶恢复测试加入第四臂mode3，保持原三臂及固定30000A/256tick。第四臂起始仅3条真实标签，不写入旧规则先验；安装既有学习过滤、live-only分区及学习根，学习根自主发出2次查询、5次筛选、6次评分、5条复验，生成先验并CAS切换；随后既有低阶挑战根CAS版本1接入5n三阶恢复。环境反馈版本随真实查询更新，宿主核对学习候选掩码、评分、查询、先验和旧的512位完整交集/复验/生产断言。若全部成功仍必须24正确产出、精确重放及账本平衡；仅此新臂允许真实Gas故障进入显式未验收测量分支，记录故障前费用、失败动作/VM费用、剩余资源、阶段和已验证输出，并要求学习及交接已完成、故障重放一致。Gas分支绝不计为生命周期验收；未提高预算、未删减输出要求。实际新臂待CI；历史学习成本5933A仍高于当前3750A余量，且新增安装费用需计入，不能预设完成。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5q/5r 原生验收与 B39f.5s 生命周期共享核心配对
- [5q CI #48943631341](https://github.com/iFrankStudio/OCEE/actions/runs/48943631341)：前缀20/20(339.70s)，紧凑回归1/1(20.29s)。四先验1/10/19/28，独立工具19612B、安装1230A、执行4729/4729/5057/5057A；共享18732B、安装1173A、执行4366A/臂。总5959/5959/6287/6287→5539A，分别省420/420/748/748A；全部结果和重放一致。仅开发工具对照。
- [5r CI #48943923769](https://github.com/iFrankStudio/OCEE/actions/runs/48943923769) @4c7393e：前缀20/20(522.24s)，紧凑回归1/1(31s)。三原臂保持26250/13295/13298A，完整生命周期第四臂学习23步5933A，安装11815A、反馈33A；已学习、已交接、动态分组1次、三阶筛选10次，在decode_call第77步真实Gas故障，故障前29835A，失败Action105A+VM60A，余0A；未复验、未发布、0产出，重放一致，明确未验收。与预置先验正例比较新增安装4800A、学习5933A、反馈5A，若后续费用相同则完整预算估计36988A（缺6988A，非实测完成值）。
- @31533d9 B39f.5s：保持原四臂，新增mode4同初始三真实标签、同30000A/256tick、同学习及三阶恢复根，仅低阶挑战改用已验证共享工具（mask模式0/score模式1），活动根加模式字节并解码1B评分；只安装共享版本，不安装独立两工具。宿主对所有臂的每次评分重新核对实际菜单、先验、完整存活位掩码和参考预测计数；保持512位交集、7条复验、24正确产出、重放与账本要求，Gas测量分支不算验收。待CI，不预设工具级收益足以闭合生命周期。
- 后续优先测量安装摊销和学习重复筛选成本（新增开销远超共享低阶工具可节省的数百A），保留历史失败；不扩大资源预算、不注入目标规则、不降产出要求。G0 GO，G1/G2 NO-GO。


### 2026-12-12 — B39f.5t 初始学习加权掩码独立成本对照
- @495b475：在原factored learning文件新增独立计费工具与单个定向测试，不接入活动根。利用既有充分正规形将54个语法身份分为29个等价组，每组仅计算一次当前输入的预测与差值；以原始7B掩码各行静态权重直接收集高位相等标志，取消逐身份除法及反复倍增打包，不丢弃原语法身份，也未预置真实标签或学习结果。
- 明确限定已有分区器支持的非空1..255B输入；该域预测≤1020，标签≥2^24直接返回全零掩码；其余差值<2^24，减1的高8位只在相等时全置位。域外输入不作为学习成功证据。四先验各用原五条学习输入、255B长输入及两条跨2^24边界的不匹配标签；逐54位独立枚举核对，记录安装、逐次费用、前五条总成本、全成本、体积、账本和精确重放。固定30000A/256tick，未改原四/五臂实验。
- 5s CI #48966039391本轮检查仍运行；5t实际收益待CI，尚未接入初始学习根。若有净收益，再按真实五次筛选成本决定是否整合；资源缺口仍不能由局部收益推断已闭合。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5s/5t 验收与 B39f.5u 初始筛选集成
- [5s CI #48966039391](https://github.com/iFrankStudio/OCEE/actions/runs/48966039391)：前缀20/20(353.51s)，紧凑回归1/1(20.61s)。原三臂26250/13295/13298A不变；完整学习mode3/4均在decode_call实际耗尽30000A且0产出、未发布、精确重放。共享臂安装11815→11777A、低阶筛选2982→3110A、评分2664→2237A、查询48→53A，至故障前29835→29503A（同解码前已完成阶段净省332A），故障动作105→437A，VM60A不变，77→76步。省下资源未足以完成解码；不能宣称两臂最终总消耗下降或完整闭环验收。
- [5t CI #48966503276](https://github.com/iFrankStudio/OCEE/actions/runs/48966503276)：前缀21/21(330.80s)，紧凑回归1/1(18.83s)。四先验全部8个样本真实输出逐54位相同，账本/重放通过。packed→weighted体积9852→9228B、安装618→579A，原五样本总成本2175→1846A（省329A/15.13%），单次常规311→253A，255B长样本440→382A，标签2^24的拒绝313→27A，8样本总3241→2510A（省731A/22.55%）。后一比例含异常标签快速拒绝，不用于生命周期预算预测。
- @5e0246a：B39f.5u保留原五臂并加入mode5，基于已通过5s的共享挑战臂，仅替换五次初始真实筛选工具，学习根重新由工具哈希构造，不安装旧筛选工具。保持全部查询、复验、CAS、512位交集、7条复验、24正确产出、真实Gas故障不算验收及重放断言；30000A/256tick不变。预期局部省329A，实际根安装/VM变化与故障位置待CI；不足以消除约7千A缺口。继续优先寻找大项安装及三阶恢复成本的结构性削减。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5v 三阶稀疏掩码分组跳过解码
- @3eec2ab：复用原三阶候选对解码器，新增8行对齐分组的真实空段检查；仅整组8B均零时直接跳8行，否则保留逐行/逐位解码。保持512个原始候选身份、升序描述、0/1/2候选精确返回和超过2个候选的拒绝标志；不缓存候选索引、不使用目标规则或先验的胜者位置。
- 在现有解码器定向测试中比较逐行和分组两工具，保留原8种掩码并加4个组边界、末组和跨组过多候选对照；固定30000A/256tick，各臂独立世界，核对真实输出、安装及逐调用费用、工具体积、账本和确定性重放。新算法可能在密集组增加分支成本，必须按真实稀疏掩码成本决定是否接入；未改变活动恢复根。
- 5u [CI #48968172526](https://github.com/iFrankStudio/OCEE/actions/runs/48968172526) 与5v [CI #48968430486](https://github.com/iFrankStudio/OCEE/actions/runs/48968430486) 本轮检查均运行中，尚无新验收。5v仅针对真实故障点的解码成本，不能单独解决完整生命周期预算缺口；保持G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5w 生命周期图标识紧凑化配对
- @1f2a459：在完整生命周期原六臂基础上加入mode6，仅对mode5的主动挑战及三阶恢复程序图执行确定性局部块名重编码（b0,b1,...）；所有Jump/Branch/RepeatBounded/RepeatScoped/Yield目标同步重编码，指令、参数、循环限制、图拓扑和工具ABI不变。重新计算程序哈希，学习根与挑战根引用真实新版本，仍按原物理字节数收费，未改变世界序列化、收费规则或安全边界。
- 每臂新增挑战/恢复程序字节数日志，保留逐阶段真实账本、独立预测断言、原五次初始筛选、两次初始查询、512位合取、7条复验、24产出要求及确定性重放；同一30000A/256tick。仅完整学习臂允许如实记录未验收的Gas故障。图名变化会改变内容哈希与重放状态，要求各臂内部精确重放，不要求不同版本状态哈希相同。暂未核实编译/验证或节约幅度，不把编码紧凑化视为个体自主创造。
- 5u/5v本轮开始时均尚在运行；不预先接入未验收的5v解码器。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5u/5v 原生验收与 B39f.5x 稀疏解码集成
- [5u CI #48968172526](https://github.com/iFrankStudio/OCEE/actions/runs/48968172526)：前缀21/21(444.59s)、紧凑回归1/1(26.40s)。mode5相对mode4安装11777→11738A、学习5933→5643A，精确实现独立预测329A净节约；首次完整初始学习臂实际完成三阶解码（Action759+VM60A），故障移至decode_ok第77步，故障前29993A、失败VM2A、余5A，未复验、未发布、0产出、精确重放，仍未验收。注意Gas故障不一定耗尽全部剩余资源。
- [5v CI #48968430486](https://github.com/iFrankStudio/OCEE/actions/runs/48968430486)：前缀21/21(299.91s)、紧凑回归1/1(17.66s)。12种掩码两工具真实输出相同、账本及重放通过。逐行→分组4222→5694B、安装266→358A；与当前恢复对应的219/251双候选调用759→406A，含一次安装净省261A。空集672→187A，跨组双候选759→538A；早期密集拒绝131→146A、64/128/192三候选371→467A，明确存在负收益分布。12次总7601→5035A不作为单次生命周期估值。
- @7903be7：新增mode7，以已验收mode5为单变量对照，仅换用已验收分组解码工具及相应真实内容哈希；未叠加待验5w图紧凑化，原七臂保留。固定30000A/256tick、原五次学习筛选、真实反馈、512位交集、七条复验、24正确产出与重放；Gas故障仍不算验收。实际集成收益待CI，261A不足以闭合全生命周期。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5w 验收与 B39f.5y 安装分项账本
- [5w CI #48968869393](https://github.com/iFrankStudio/OCEE/actions/runs/48968869393)：前缀21/21(453.36s)，紧凑回归1/1(26.57s)。mode5→6挑战根22090→21229B、恢复根38703→36531B，合计60793→57760B（省3033B），实际安装11738→11549A，净省189A；故障前29993→29804A，已完成解码但下一VM段耗尽196A，仍未复验、未发布、0产出，精确重放。所有已完成动作阶段费用不变，故只将节约归于安装。
- @c0401eb：B39f.5y不新增实验臂或改变任何活动程序，逐项记录每次真实初始化Write的物理字节数及Action+VM费用（旧解释器、挑战共享/独立工具、三阶工具、学习工具及三根、初始数据、活动指针）。拒绝重复分类和未知对象，分项合计必须等于原setup费用。后续按最大项定位结构复用/死参数消除，而非在未知账本下继续盲目局部优化。CI待验；5x本轮检查仍运行。固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5x/5y 验收与 B39f.5z 学习根跨块参数活性消除
- [5y CI #48969826668](https://github.com/iFrankStudio/OCEE/actions/runs/48969826668)：前缀21/21(337s)，紧凑回归1/1(20.03s)，原8臂真实安装逐对象账本精确平衡。mode7对mode5安装11738→11830A、解码759→406A、解码前后已完成阶段净省261A，故障移至fresh_3（第77步，故障前29732A、失败VM262A、余6A），未复验、未发布、0产出，精确重放。5x独立CI #48969304114亦成功。
- mode5真实安装11738A中学习根53405B/3340A、恢复根38703B/2421A、挑战根22090B/1383A，三根共7144A(60.86%)；学习根占28.45%且为最大单项。优先精简学习根，不改变世界安装计价或供给。
- @413d905、@0f3d8ee：新增构造时跨块逆向活性分析，保留所有指令操作数（含可能报错的无用计算）、返回/分支/作用域/世界动作实参、入口参数和Yield反馈槽；从这些活性根沿真实边迭代至不动点，删除未被使用的转发值与对应参数，保持指令、控制流、循环限额、反馈和外部ABI。原程序和新程序均经原VM验证。明确不支持图编辑指令，不修改运行时。mode8仅对已验收mode5学习根实施该变换，原8臂保留；强制参数数量和字节数减少，记录真实安装与运行成本，保留原5次筛选、6次评分、2次初始查询、5次初始复验、512位合取、7条复验、24产出、账本及精确重放断言。CI未验，不能预称实际收益或行为等价已获得实验证明。仍固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6a 学习根三处规范候选计数压缩
- @cafea7d、@8c91113：针对安装账本最大项53405B学习根，定位三处重复展开的规范候选计数块（3/4/5标签阶段）。由实际语法规范代表集合生成7B静态代表掩码，逐字节求三个真实筛选掩码交集、与代表掩码相交，再用通用256项popcount表统计相同存活基数。替换每个原29候选逐位除法/加法的展开段，保留原结果寄存器、空集/单例门槛、其余控制流、反馈和所有原始候选身份。构造时严格匹配原指令前缀，要求恰好替换三处并通过原VM验证。没有缓存任何目标预测或真实标签。
- 新mode9与已验收mode5对照，独立于待验5z活性分析，不改变世界或VM计价。原九臂保留，要求学习根字节数缩小且参数数量不变，并沿用所有初始查询、独立筛选/评分、复验、CAS、三阶交集、产出及账本断言。固定30000A/256tick；实际安装和运行成本待CI。此开发集单生命周期不能证明所有输入域行为等价，表载入成本也须实际计量。
- 5z [CI #48972525824](https://github.com/iFrankStudio/OCEE/actions/runs/48972525824) 本轮开始查询仍运行；未将其结果预设为成功。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.5z 验收与 B39f.6b 已验收优化累计配对
- [5z CI #48972525824](https://github.com/iFrankStudio/OCEE/actions/runs/48972525824)：前缀21/21(357.96s)，紧凑回归1/1(20.44s)。mode8对mode5学习根参数371→346、53405→52747B、安装3340→3299A，总安装11738→11697A，净省41A；已完成动作阶段费用相同，故障前29952A、decode_pair第77步失败VM46A、余2A，仍未复验/发布/产出，精确重放。活性消除有实测局部收益，但远非完整资源闭环。
- @5ec38ff：mode10累计叠加已分别验收的共享挑战工具、加权学习筛选、挑战/恢复根名压缩、分组解码和学习根参数活性消除，保留全部原十臂；不叠加尚未验收的6a计数替换。真实哈希重新构造，各阶段安装、执行费用及完整状态独立重放；对mode5已完成解码阶段估计额外净省189+261+41=491A，待实际测量，不将其视为已验证可加性。固定30000A/256tick，全部学习、反证、512位交集、7条复验及24产出条件不变；Gas故障仍不算验收。
- 6a [CI #48973138971](https://github.com/iFrankStudio/OCEE/actions/runs/48973138971) 本轮首次查询仍运行；6b尚待CI，G0 GO/G1,G2 NO-GO。累计结果用于确定剩余预算缺口，不能取代更大的结构性成本削减。


### 2026-12-12 — B39f.6a/6b 验收与 B39f.6c 累计计数压缩
- [6a CI #48973138971](https://github.com/iFrankStudio/OCEE/actions/runs/48973138971) 已成功；[6b CI #48973444239](https://github.com/iFrankStudio/OCEE/actions/runs/48973444239) 前缀21/21(335.99s)、紧凑回归1/1(18.97s)。6b内重复验证mode9：学习根53405→48899B、安装3340→3059A（省281A），学习阶段5643→5496A（省147A），到同一解码阶段合计净省428A；故障推进至score，第77步前29565A，失败Action104+VM331A，余0A，未发布/产出，精确重放。此结果仅支持当前受控轨迹，不是任意输入等价定理。
- mode10累计5项优化相对mode5安装11738→11600A，解码759→406A，净省491A，与单项和一致；首次完整初始学习臂实际完成第三阶消歧评分（Action125+VM331A），故障前29958A、失败VM40A、余2A，第78步b33，未取得第七反馈、未复验/发布、0产出，精确重放。
- @f5385b5：新增mode11，在mode10上先执行已验收6a规范代表计数替换，再实施5z活性分析，其他所有工具、控制流及反馈不变；保留原11臂、全部原断言、固定30000A/256tick。累计净节约预期为332+329+189+261+41+428=1580A（相对mode3同阶段，非完整完成实测）；按旧正例后续成本外推，完整仍约需35408A，缺5408A，此数仅预算规划，不当作实际完成值。实际组合收益待CI。
- 下一优先方向：审查真实24个生产输入的共同前缀，研究通用有界批量解释与增量特征提取；不能以减少正确产出数量、缓存目标答案、跳过七条独立复验或提高预算换取通过。现有单个生产输入独立执行的基线仍保留，先行独立计费对照再考虑集成。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6d 四前缀增量生产解释器独立对照
- @e2b2fa4：新增独立计费批量解释器，输入真实10B规则描述、1B起始偏移和完整原始前缀；每次从原始已见前缀计算XOR，再连续处理四个8B新增片段，递推实际长度/XOR/首末字节特征，按运行时描述执行基础规则和三次Add/Xor编辑，返回四个小端U16预测。只支持合法描述与本开发任务的32B增量、总长度≤192B；不是通用任意任务接口，不接收宿主预计算的特征或答案。
- 独立原生对照三种先验/编辑组合和不同原始字节序列；24次原定长解释与6次四前缀批量解释必须逐项匹配宿主独立预测，全部24项产出不减。两臂都安装原独立解释器（后续七条复验仍需），批量臂另计新工具安装，记录真实Action+VM费用、物理体积、完整账本及精确重放。固定30000A/256tick，尚未接入自主根；单次Gas上限、批量调用是否净省资源均待实际CI。没有改变世界规则、资源供给或正式验收条件。
- 6c [CI #48974211829](https://github.com/iFrankStudio/OCEE/actions/runs/48974211829) 本轮开始检查仍运行，尚无组合实测。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6c/6d 验收与 B39f.6e 真实调度批量生产对照
- [6c CI #48974211829](https://github.com/iFrankStudio/OCEE/actions/runs/48974211829) 已成功；[6d CI #48974944100](https://github.com/iFrankStudio/OCEE/actions/runs/48974944100) 前缀22/22(537.21s)、紧凑回归1/1(30.69s)。6d内重复验证mode11：学习根48241B/3018A，安装11319A，学习5496A；首次完整学习臂实际获得第七反馈且执行第一候选复验，故障前29970A、失败VM30A、余0A、第82步b41，尚未完成两候选复验或七证据全复验，未发布、0产出，精确重放。6a与5z组合效果在已完成阶段符合单项节约。
- 6d独立批量工具三组先验/编辑/输入各24个正确产出，24→6次真实EXEC，安装250→553A（原解释器保留）、执行2364→2352A、总2614→2905A，净增加291A，全部精确重放；不能以调用次数下降宣称净资源收益。但该对照未计活动根逐次调度、输入构造与反馈成本，故尚不能据此否决根级批量化。
- @347f09c B39f.6e：先做单变量端到端生产对照，而非直接叠加完整学习臂或新合并解释器。新增mode12，以已验收mode0的预置先验+主动反证+三阶恢复为基线，所有反证、候选筛选、两次候选复验、七条全复验、发布及持久读取不变，仅生产循环从24次单项调用改为6次四前缀调用；真实批量工具额外安装费用纳入分项账本，根校验每批返回8B后才进入下一批，宿主逐项独立核对全部24个值。原12臂保留；正例不允许Gas故障作为成功。固定30000A/256tick，原解释器保留供独立复验。实际根级净收益待CI；若不足再考虑同一解释器共享计算或描述解码提升。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6e 验收与 B39f.6f 全生命周期批量生产集成
- [6e CI #48977356600](https://github.com/iFrankStudio/OCEE/actions/runs/48977356600)：前缀22/22(353.43s)、紧凑回归1/1(19.49s)。mode0与12均完成全部七证据复验、发布及24正确产出，精确重放。安装7015→7352A（增加337A），生产阶段4027→2893A（工具2364→2352A、根VM1663→541A），末段内部18→48A；完整恢复26250→25483A，净省767A(2.92%)，93→76步。独立工具负收益291A不代表端到端负收益，主要收益来自实际根调度开销减少。仍仅预置先验恢复对照。
- @d58ff52：新增mode13，以已验收mode11累计优化为基线，加入6e批量生产根并紧凑重编码，真实安装批量工具及独立复验解释器；保留原13臂、各阶段独立账本与全部24个产出断言，强化两候选对第七反馈的真实预测值核对（不只核对描述/输入）。固定30000A/256tick，未改变初始三标签、真实请求、原始候选身份、七条独立复验及发布门槛。按6e净节约外推，完整生命周期约34641A，仍缺4641A；实际累计收益未验。由于批量工具先安装、收益在后续生产阶段，预算故障可能比mode11更早，不能将故障位置提前解释为完整成本恶化，也不能将未实现的后段节约算作实测。
- 后续优先削减反证、三阶筛选等发布前高成本阶段，并考虑受限延迟安装的真实费用和因果对照，不靠放宽预算或省略必要复验。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6f 原生验收与 B39f.6g 三阶单例存活行筛选
- [6f CI #48979239347](https://github.com/iFrankStudio/OCEE/actions/runs/48979239347)：前缀22/22(471.49s)、紧凑回归1/1(26.29s)。mode13安装11654A，比mode11增加335A；学习、低阶反证、动态分组及10次三阶筛选、解码、评分、第七条真实反馈均完成。第82步b37、故障前29946A、失败VM43A、余11A，在首次候选复验调用前Gas故障；未发布、0产出，精确重放。批量后段收益未实际产生，仍未验收完整闭环。
- @3f72ccf：新增单例感知三阶八行筛选器。保留现有空行跳过及多存活位的packed精确路径；计算实际第二编辑预测后，通过live & (live-1)==0识别单例行，用通用FindByteStrided在8项位权表定位唯一第三编辑，实际执行该Add/Xor并比较真实标签，仅保留正确存活位。没有删减候选身份、预置胜者或改动世界VM；明确沿用合法输入/描述及原目标范围。
- 新增一项独立计费对照，三先验、六条真实观察，首观察按相同真实等值分组复用，后续逐样本计算；逐512位宿主参考核对、计量单例行数量、调用次数、安装/执行总成本和精确重放。密集行新增判定费用可能抵消收益，测试不预设净节约，不接入活动根。原累计臂及30000A/256tick、七证据复验和24正确产出要求均不变。待CI，G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6g 负收益验收与 B39f.6h 逆目标双索引筛选
- [6g CI #48980358478](https://github.com/iFrankStudio/OCEE/actions/runs/48980358478)：前缀23/23(352.30s)、紧凑回归1/1(19.25s)。三个先验输出及精确重放一致，单例行分别8/8/4；packed→singleton安装537→713A、执行4428→4668A或4612→4852A，三组含安装均净增加416A。拒绝集成，保留负收益证据。
- @40e54e9、@a69d7b6：新增独立文件b39_indexed_third_filter.rs及注册。对真实标签反解得到的八个11位逆目标，构造32B低5位索引和64B高6位索引，每个目标的唯一候选位分别写入两张表；第二编辑实际预测的两索引结果按位相交，即精确匹配完整逆目标的全部第三编辑。替代逐行8次高位比较，不缓存标签、预测或获胜描述；沿用旧标签域拒绝和空行跳过，索引生成也计费，应用已验收保守参数活性消除。
- 三先验六观察与6g相同，逐512位独立核对、首观察等值分组同样处理；另在192/255B输入和2047/2048边界标签核对完整11位键与拒绝。原工具及新工具分别独立安装，记录主轨迹与边界费用、重放及账本。表构建成本和密集/稀疏分布收益待CI，不预设净节约，不接入活动根；30000A/256tick及原完整生命周期验收要求不变。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6i 低阶共享筛选评分的精确双索引核心
- @80cf3eb：独立于6h三阶工具的结果，在已验收低阶共享mask/score ABI内替换公共72候选比较核心。每次真实调用根据当期输入和目标（评分模式只使用真实先验预测）生成8个11位逆目标，分别写入32B低5位索引和64B高6位索引；九个实际前缀预测通过两表交集获得精确8位匹配，保留72个原候选身份及别名，原监督掩码9B与无标签一致计数1B规约不变，保留旧标签范围检查，应用保守参数活性消除。索引构建成本完整计费。
- 四先验、六观察/四菜单，与5q已验收共享工具独立配对；逐72位真实输出及评分数独立核对，额外192/255B长输入、2047/2048标签和无标签评分边界。分开记录安装、六筛选、四评分、附加边界成本及确定性重放；主轨迹不混入额外边界费用。30000A/256tick，不预设净节约，未接入活动根。6h [CI #48982626110](https://github.com/iFrankStudio/OCEE/actions/runs/48982626110) 本轮检查仍运行；G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6h/6i 逆目标双索引验收与 B39f.6j 低阶集成
- [6h CI #48982626110](https://github.com/iFrankStudio/OCEE/actions/runs/48982626110) 成功；[6i CI #48982877760](https://github.com/iFrankStudio/OCEE/actions/runs/48982877760) 前缀25/25(323.40s)、紧凑回归1/1(17.94s)。6h三阶双索引逐位及边界均正确、精确重放，但安装537→574A，主轨迹4965→5102A（先验1/10）和5149→5416A（先验28），分别净增137/267A，不集成；边界3691→3671A不足以推翻主轨迹结果。
- 6i低阶共享双索引四先验六筛选四评分及长输入/边界全部一致、精确重放。体积18732→13861B，安装1173→869A，六筛选2470→1762A，四评分1896→1424A，主轨迹5539→4055A，净省1484A(26.79%)；附加边界4160→3452A。相同索引技术在不同工作负载具有不同净收益。
- @628adf5：新增mode14，以mode13累计完整学习生命周期为对照，仅替换低阶共享核心，保持相同模式0/1 ABI、活动根行为、全部真实查询、原始72/512候选、两候选复验、七证据复验、24正确产出、分项账本及精确重放。新工具哈希真实传递，旧工具不重复安装，保留原14臂。固定30000A/256tick；预计可净省1484A（未计根交互的实际组合差异），全生命周期规划估计34641→33157A，仍缺3157A，非完成实测。实际故障位置及费用待CI。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6k 同观察双组逆目标索引复用
- @2c5b9ba：在6h独立模块新增同一真实观察的双组密集筛选器，输入prior4、两个第一编辑序号（第二个255表示缺席）及真实JSON标签，一次构建32B低位/64B高位逆目标索引，至多两组共享。每组动态计算实际第一、第二编辑预测，索引交集精确返回全部8行原始掩码，不预存目标或删减身份。仅用于初次全活密集筛选，后续稀疏筛选仍由原工具完成。沿用合法输入/描述及标签范围，未改世界或VM。
- 独立三先验×三观察（原反证、另一短输入、192B长输入），按各观察实际等值第一编辑代表配对，旧工具逐代表调用、新工具每次最多两代表；宿主重建并独立核对完整512位掩码，包括奇数组末次单代表；比较真实安装、执行、逐观察调用和费用，批量臂仍计原稀疏工具安装，避免漏计新增代码。固定30000A/256tick，精确重放和账本；单次Gas上限及净收益待CI。暂不接入活动根。
- 6j [CI #48984709777](https://github.com/iFrankStudio/OCEE/actions/runs/48984709777) 本轮首次查询仍运行，不能预称累计净收益；本轮未改变原完整生命周期验收。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6j/6k 原生验收与 B39f.6l 双组筛选完整生命周期集成
- [6j CI #48984709777](https://github.com/iFrankStudio/OCEE/actions/runs/48984709777) 成功；[6k CI #48985389074](https://github.com/iFrankStudio/OCEE/actions/runs/48985389074) 前缀26/26(499.41s)、紧凑回归1/1(27.59s)。mode14相对mode13实际安装11654→11350A、低阶筛选动作2470→1762A、评分动作1896→1424A，根VM费用不变，净省1484A，独立预测得到实测组合支持。首次完成两候选复验、证据绑定并实际完成七证据中的五次独立全复验；第92步b55第六次调用Gas故障，故障前29854A、失败Action72+VM74A、余0A，未发布、0产出，精确重放。仍未验收。
- 6k独立双组筛选三先验各三观察均512位掩码正确及精确重放。先验1/10调用17→9次、含安装11787→5475A；先验28调用15→9次、10552→5276A。当前实际生命周期只使用首观察，先验1的四代表4→2调用、执行2464→864A，另装10892B/683A工具，故该首观察独立净省917A（未计根改动）。不可将三观察收益6312A外推为当前生命周期收益。
- @28460f7、@1669ba8：新增mode15对mode14，仅改变首观察的密集筛选调度。活动根从真实付费等值组映射收集代表，按实际代表顺序组成最多两组一批（末单组以255标记），严格验证返回8/16B，再按映射恢复完整64B原候选掩码；后续五观察稀疏筛选使用原工具。新增工具安装真实计费，宿主核对当前两个配对调用的实际输入、逐位返回、原六次稀疏调用及完整512位合取，tc仍计逻辑代表/稀疏处理数10，pair_calls单列实际调用2次。保留原15臂及全部独立复验、24产出、账本和精确重放；30000A/256tick不变。实际根的收集/展开开销和净收益待CI，按独立工具首观察外推完整需求33157→32240A，尚非实测且仍缺2240A。G0 GO/G1,G2 NO-GO。


### 2026-12-12 — B39f.6l 完成真实学习—复验—发布链路；B39f.6m 局部SSA压缩
- [6l CI #48987599364](https://github.com/iFrankStudio/OCEE/actions/runs/48987599364)：前缀26/26(456.44s)、紧凑回归1/1(26.39s)。mode15首次从三条真实初始标签完成学习、两轮学习查询、主动反证、三阶512候选筛选、两候选复验、七条独立全复验及真实新规则发布，精确重放。安装11350→12290A，双组工具683A、恢复根额外257A；首观察原工具2464→864A，整个三阶筛选含根VM原5290→3820A（864+257+1964+735），净省1470A执行及净530A总成本。第95步首次批量生产Gas故障，故障前29699A、失败Action251+VM50A、余0A，0产出、accepted=false。发布不等于完整生命周期通过。
- @9cec853、@d45d1ff：新增mode16，仅在已验收mode15的三活动根实施局部SSA alpha重命名，将每块独立参数/指令标识按定义次序密集编码，完整重映射操作数及终结器（保留所有常量、块目标、边参数次序、循环上限、scope语义、世界调用和反馈）；逐根验证并断言规范字节体积下降，使用实际哈希链与真实安装费用。不用于读取/编辑自身图结构的程序，不修改工具语义、世界VM或计费规则。保留原16臂、30,000A/256tick及所有复验和产出断言，真实费用和轨迹待CI。
- 依6l实测发布前29699A，若后段批量生产延续6e实测2893A、结束内部48A，则完整需求约32640A（缺2640A）；相对之前32240A外推，实际根收集/展开及新增安装使缺口扩大。此为规划估算，不算完成证据；下一步仍需降低安装与学习/生产成本，不能扩大资源或省略正确产出。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6m 首次正确生产与 B39f.6n 工具局部SSA压缩
- [6m CI #48989252976](https://github.com/iFrankStudio/OCEE/actions/runs/48989252976)：前缀26/26(356.69s)、紧凑回归1/1(19.29s)。mode16学习根48241→45268B、挑战根21229→20351B、恢复根41167→39585B，安装12290→11951A，实际净省339A，已完成公共前段费用完全一致。首次从三初始标签完成全复验、发布并实际得到4项正确生产输出；首批377+50A，第96步第二批Gas故障，故障前29787A、失败Action122+VM91A、余0A，精确重放，accepted=false。完整24产出仍未实现。按6l真实发布前费用与6e后段成本外推，当前完整需求约32301A（缺2301A），非实测。
- @1f651fb：新增mode17，仅扩展已经验证的局部SSA重命名至11个实际安装工具（先验解释器、学习筛选/分区、共享低阶、首组映射、双组密集筛选、稀疏三阶、三阶解码/评分/复验、批量生产）。逐工具验证，规范字节体积不减者保留原表示；重新构造真实哈希依赖链及三个活动根，实际安装和执行仍计费。保留mode0..16对照，原输入输出、候选身份、查询、七证据复验、发布与24正确产出断言不变，固定30000A/256tick。实际节省和新故障位置待CI，不能提前算作验收。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6o 批量生产解释器循环不变量外提
- @e1dc61e：在原四前缀生产解释器上新增构造时局部不变量分析，仅外提依赖实际运行时10B描述和常量的字段解码、掩码与深度运算；输入长度/XOR/首末字节、每次实际特征读取与预测仍在循环内，保持四输出/调用及原ABI，不缓存目标、胜者或生产值。按依赖复制必需常量，真实携带计算结果，原块循环上限和输入范围检查不变；经VM验证、保守活性分析和局部SSA重命名。当前仅实验合法描述域，不宣称非法描述错误顺序等价。
- 新增独立三种先验/混合Add-Xor编辑及不同192B原始序列，每组6次真实批调用逐项独立核对24个预测，以同样SSA压缩的原解释器为对照，单独记录物理安装及执行费用，完整账本和精确重放。循环携带参数、一次解码和额外代码的真实净收益待CI；不接入活动根，不预设6n成功。
- 本轮读取最新main 5a102e0（6n研究记录），[6n CI #49089732295](https://github.com/iFrankStudio/OCEE/actions/runs/49089732295) 首次检查仍运行。现有最佳已验收完整学习轨迹仍为6m的4/24正确产出、未完整闭环。固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6n/6o 原生验收与 B39f.6p 生产不变量集成
- [6n CI #49089732295](https://github.com/iFrankStudio/OCEE/actions/runs/49089732295) 成功；[6o CI #49089885264](https://github.com/iFrankStudio/OCEE/actions/runs/49089885264) 前缀27/27(590.89s)、紧凑回归1/1(30.85s)。mode17相对mode16，安装11951→11708A（净省243A），已完成各执行阶段费用相同，七证据复验、发布和首批4正确产出、精确重放均保留；第96步第二批Gas故障，故障前29544A、失败Action365+VM91A、余0A，accepted=false。完整需求规划估算32301→32058A（缺2058A），非完整实测。
- 6o三个合法描述与不同输入序列全部24个正确输出、账本和精确重放一致；原SSA工具→外提工具体积4559→5677B，安装287→357A（增70A），六次执行2352→2040A（省312A），含安装2639→2397A，三组各净省242A（9.17%）。收益来自运行时描述不变量外提，非减少任务数量或使用宿主预测。
- @d07ab1f：新增mode18，以mode17为对照，仅选择已验收外提版生产解释器，重新构造真实内容哈希依赖链，原18臂保留。仍需七条独立复验、真实发布、24正确产出、精确账本与重放，固定30000A/256tick；规划估计32058→31816A（缺1816A），实际前段多70A安装、首两批执行预计省104A，能否完成第二批须实测。CI待验，未改变世界资源规则或正式验收门槛。下一优先方向为消除重复的学习/挑战根参数转发和融合可复用的候选工具逻辑，按真实安装与执行账本决定，避免无限微优化。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6q 挑战/恢复活动根跨块参数活性消除
- @8a166c9：新增mode19，与mode18保持同样工具、哈希依赖构建、学习根及四前缀生产优化，仅将已在学习根、部分工具验证的保守跨块参数活性消除扩展到挑战根与恢复根，并在局部SSA压缩之前执行。保留所有指令及其操作数、入口、反馈槽、分支/循环作用域、世界动作及返回值；仅删除不被后继使用的转发参数和对应实参。记录两根独立变换前后规范字节数及参数数，断言体积不增，原VM验证和实际安装计费不变。预期主要收益为减少安装，运行成本是否变化由账本判断。
- 保留mode0..18、真实输入/输出、完整72/512候选审计、七条独立证据复验、真实发布、24正确产出、账本与精确重放，固定30000A/256tick；6p [CI #49093165531](https://github.com/iFrankStudio/OCEE/actions/runs/49093165531) 本轮首次检查仍运行，mode19仅为条件性累计对照，不预设6p或6q成功，不增加资源或削弱验收。现有经原生验收完整学习轨迹仍为4/24正确产出，规划缺口1816A依赖6p累计外推，不是实测。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6p/6q 原生验收与 B39f.6r 三阶密集/稀疏筛选融合
- [6p CI #49093165531](https://github.com/iFrankStudio/OCEE/actions/runs/49093165531) 成功；[6q CI #49093389822](https://github.com/iFrankStudio/OCEE/actions/runs/49093389822) 前缀27/27(383.27s)、紧凑回归1/1(18.71s)。mode18安装11778A，完成七证据复验、真实发布及首次8/24正确生产，前两批工具656A、根VM141A；第97步后续内部段Gas故障，故障前29984A、失败VM16A、余0A，精确重放。mode19恢复根39585→39533B、参数368→366，挑战根20351B/145参数不变，实际安装11778→11774A（净省4A）；8/24输出不变，故障前29980A、失败VM20A、余0A。以既有后段费用外推完整需求31816→31812A，仍缺1812A；非完整运行证据。参数微优化边际收益已很低。
- @aae857e：B39f.6r 新增独立融合工具及配对实验，将双组密集筛选与后续单组稀疏交集统一至同一动态逆目标索引核心，mode0/1规范化输入后共享实际特征计算、索引构建与八行输出；保留完整原候选身份，稀疏结果逐行与实际存活位相交，密集使用全255掩码。三先验六条真实观察，逐实际双组输出、稀疏交集与最终512位合取独立核对；旧工具两次安装与融合工具一次安装真实计费，记录总费用及精确重放。现阶段仅验证原合法描述、输入及标签域；高标签拒绝返回形式尚未完整对齐双组ABI，密集计算也可能增加稀疏阶段成本，不能直接集成或预称净收益。固定30000A/256tick，不改验收门槛，G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6r 负收益验收与 B39f.6s 初始学习逆深度匹配
- [6r CI #49095834733](https://github.com/iFrankStudio/OCEE/actions/runs/49095834733)：前缀28/28(497.80s)、紧凑回归1/1(26.48s)。三先验真实筛选掩码与完整512位合取一致、精确重放。融合工具体积18157→12866B，安装1139→807A（省332A），但先验1/10执行2828→3380A、总3967→4187A（净增220A）；先验28执行2729→3764A、总3868→4571A（净增703A）。拒绝接入，保留密集与稀疏独立工具及负收益证据；边界兼容性未完整证明。
- @cd00316：新增独立初始学习逆深度加权筛选器。原29个规范组、54个原语法身份、7B掩码、输入与标签范围检查不变；三个真实深度逆目标一次计算，分别与当前基础预测比较（mod 2^24，合法预测与标签均在该范围，故等价），避免每组重复加深度偏移；复用相同静态位权常量，局部SSA紧凑化。没有缓存任何真实标签、获胜描述或预测值。
- 对已SSA压缩的原加权工具，四先验、原五次学习输入、255B长输入、标签上界及深度减法下溢边界独立逐54位核对，分列安装、五次主轨迹总费用和扩展边界费用，账本和精确重放。固定30000A/256tick，未接入活动根，实际收益待CI。当前已验证最佳8/24正确产出，规划缺口1812A，尚未完整验收；G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6s 原生验收与 B39f.6t 逆深度学习集成
- [6s CI #49098435354](https://github.com/iFrankStudio/OCEE/actions/runs/49098435354)：前缀29/29(531.57s)、紧凑回归1/1(26.71s)。四先验各14样本逐54位真实掩码、包括深度减法下溢及高标签边界，均正确且精确重放。原紧凑加权→逆深度工具8933→7595B、安装561→477A、常规每次253→216A（4B样本255→218A），前五次含安装1828→1559A，净省269A（14.72%）；扩展全样本4868→4303A，净省565A，不用于生命周期估算。
- @1d8ad92：新增mode20，对mode19仅换用已验收逆深度初始筛选工具，真实哈希重新构建学习根，旧工具不重复安装。保留mode0..19及全部初始真实标签、查询、学习和反证、72/512位候选、两候选与七证据独立复验、发布、24正确生产、账本和精确重放条件。固定30000A/256tick；主轨迹预计省269A，完整规划估计31812→31543A（缺1543A），尚非完整实测，能否推进第三批需实际CI。当前已验收最佳仍为8/24正确产出，未开放式演化突破。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6u 初始学习分区评分紧凑描述解码
- @e9feab8：独立分区工具对照，按原54个静态语法身份构造每身份1B的描述编码（两特征索引、运算位、深度位）；从实际存活序号读取并解码，实际查询长度与双倍长度在初始化时计算一次并传递。原29个规范代表、三个真实掩码交集、动态直方图、最大预测桶计数、输入范围及候选遍历语义不变；保守活性分析及局部SSA紧凑化，不缓存预测、标签或获胜描述。
- 四先验，分别在3/4/5真实标签约束后的存活集、原短查询菜单和192/255B长查询对照独立最大桶计算；另加入全活集的两条短查询密集对照，分开记录安装、密集费用、各阶段存活数/费用、总账本及精确重放。旧SSA紧凑工具为基线。新表和携带参数可能增加安装开销，密集单次Gas上限亦待验，尚未接入活动根；不能预称净节约。
- 6t [CI #49100487446](https://github.com/iFrankStudio/OCEE/actions/runs/49100487446) 本轮首次检查仍运行。保留30,000A/256tick、七条独立证据复验及24正确产出门槛。当前已验证8/24，1543A规划缺口依赖6t未验累计成本，非实测完成值。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6t/6u 原生验收与 B39f.6v 流式规范存活集分区
- [6t CI #49100487446](https://github.com/iFrankStudio/OCEE/actions/runs/49100487446) 成功；[6u CI #49101092887](https://github.com/iFrankStudio/OCEE/actions/runs/49101092887) 前缀30/30(487.92s)、紧凑回归1/1(26.86s)。mode20安装11774→11690A、学习阶段5496→5311A，净省269A，实际证实独立预测。完成七证据全复验、发布与8正确产出；第97步第三批真实EXEC触发Gas故障，故障前29711A、失败Action196+VM93A、余0A，精确重放，accepted=false。规划全成本31543A（缺1543A），尚非完整实测。
- 6u四先验各26查询评分正确且精确重放，但紧凑描述安装631→692A、密集两查询3692→3646A，3/4/5标签稀疏阶段费用5240/3840/3140→5256/3872/3180A；总16543→16646A，净增103A。不集成，保留负收益。
- @b59b5a9 B39f.6v：独立流式分区器，将三实际7B证据掩码与规范代表掩码的交集逐行计算，取消初始化中展开的七行交集、临时掩码拼接；原直方图、实际规则预测、最大桶数、候选身份与循环上限不变，移除纯转发块，保守活性与局部SSA压缩。四先验各全活/3/4/5标签分布、短查询及192/255B长输入，独立精确桶计数、安装/执行分项、账本和重放。原紧凑live工具为基线，实际费用及单次Gas约束待CI，未接入活动根。固定30000A/256tick，G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6v 原生验收与 B39f.6w 流式分区器集成
- [6v CI #49102361698](https://github.com/iFrankStudio/OCEE/actions/runs/49102361698)：前缀31/31(531.21s)、紧凑回归1/1(26.34s)。四先验各26查询评分全部正确且精确重放。原紧凑live→streamed体积10060→7681B、安装631→483A（省148A）；密集两查询3692→3582A，3/4/5标签各8查询5240/3840/3140→5000/3616/2924A，全部总费用16543→15605A，净省938A。该938A涵盖26查询，不可直接外推到完整生命周期。
- @9c87337：新增mode21，以mode20为单变量对照，仅换用已验收流式分区评分工具，实际哈希重新构造学习根、旧分区器不重复安装，保留mode0..20、真实三初始标签、全部6次学习评分与查询、72/512位候选、七证据独立复验、真实发布及24正确生产条件，固定30000A/256tick、账本与精确重放。以实际主轨迹3/4标签阶段每次平均节省28–30A估算，六次评分约节省168–180A，加安装148A约省316–328A，规划完整需求31543→31215–31227A，仍缺1215–1227A；未计不同短查询的真实费用差异，非实测。当前已验证最佳8/24，第三批尚未完成，实际mode21故障位置待CI。G0 GO/G1,G2 NO-GO。


### 2026-12-13 — B39f.6w 原生验收与 B39f.6x 更宽生产批次
- [6w CI #49103560179](https://github.com/iFrankStudio/OCEE/actions/runs/49103560179)：前缀31/31(432.33s)、紧凑回归1/1(21.14s)。mode21安装11690→11542A、学习阶段5311→5137A，实际净省322A。完成七条全复验、真实发布、三批共12项正确生产，生产动作993A、根VM234A；第98步第四批Gas故障，故障前29819A、失败Action84+VM97A、余0A，精确重放，accepted=false。基于此前后段成本估算完整需求31543→31221A，缺1221A，非完整实测。
- @cda5ac9：新增4/8/12前缀宽度独立对照，沿用已验收描述不变量外提解释器，只改变真实原始输入范围检查、每批循环上限及输出数量，仍需完整24项正确产出。三种先验/混合编辑/不同192B输入序列，每批实际输入包含完整原始前缀，逐项独立核对输出；计量安装、各批真实Action+VM费用、精确账本和重放。宽批若触发原单次Gas上限，明确记录未验收，不以失败当节约。未修改活动根、世界VM或计价，新增工具实际收益及可运行宽度待CI。固定30000A/256tick，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.6x 原生验收与 B39f.6y 宽批集成
- [6x CI #49105602664](https://github.com/iFrankStudio/OCEE/actions/runs/49105602664)：前缀32/32(636.79s)、紧凑回归1/1(30.99s)。ordinal 1/10/28 三组、4/8/12三宽度均24/24正确，无Gas故障，精确重放。安装均357A/5677B；批次费用分别[325,331,337,343,349,355]、[587,599,611]、[853,871]，执行总计2040/1797/1724A，净省243/316A（12宽节省15.49%）。
- 新增mode22，严格以mode21为对照，仅替换12宽解释器并同步根循环2批、每批24B返回长度、真实原始前缀范围与宿主逐项校验。重建真实哈希，旧mode0..21及固定30000A/256tick、三初始标签、七证据独立复验和真实发布不变。独立费用估计完整需求31221-316=30905A（未计根调度变化，非实测），仍缺905A；实际完整生命周期结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.6y 原生验收与 B39f.6z 安装图标识符压缩
- [6y CI #49107325310](https://github.com/iFrankStudio/OCEE/actions/runs/49107325310)：主实验32/32(368.60s)、紧凑回归1/1(18.63s)。mode22安装仍11542A，所有非生产阶段费用与mode21一致；七条独立复验、真实发布，首个12宽批次853+58A，12/24正确。故障前29503A（mode21同12产出29819A，实际净省316A），第96步第二批Gas故障，失败Action374+VM123A、余0A，精确重放，accepted=false。不得把CI绿色解释为完整生命周期通过。
- 新增mode23，以mode22为单变量对照，保持12宽生产、原始ABI、全部学习及独立复验，使用已在活动根验收的局部块名/边重命名对11个安装工具及学习根做同构压缩，仅在canonical字节数严格减少时选用。记录每个图前后体积，真实哈希逐级重建，原mode0..22保持不变；指令、参数、循环界、数据、VM和计价不变。30000A/256tick，仍需24正确产出、精确重放及账本。安装收益与是否完整通过均待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.6z 原生验收与 B39f.7a 局部公共子表达式消除
- [6z CI #49109669869](https://github.com/iFrankStudio/OCEE/actions/runs/49109669869)：主实验32/32(581.32s)、紧凑回归1/1(30.92s)。11工具块名压缩全部减小，学习根45268→45320B候选被拒；真实安装11542→11471A（省71A），各执行相位完全一致，12/24正确、七证据复验、发布；故障前29432A，第96步第二批Gas故障，失败Action445+VM123A、余0A，精确重放，accepted=false。
- 新增mode24，以mode23为唯一对照：对已安装工具与三活动根仅实施块内SSA常量/标量公共子表达式消除。只删除同一块内先前已经执行的相同操作及相同不可变操作数，完整重映射后续操作数及终结器（含scope/yield），不跨块、不跨条件/循环/世界动作，不提前执行或改变输入、证据、语法、生产和计价。未对图编辑、IO或字节变换指令做消除。逐图静态验证，规范字节不增长且指令减少才选用；记录前后字节数/指令数，实际哈希逐级重建，保留mode0..23。仍固定30000A/256tick、全部七证据复验、24正确生产、账本及精确重放。净收益及完整结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7a 原生验收与 B39f.7b 局部死指令消除
- [7a CI #49115745052](https://github.com/iFrankStudio/OCEE/actions/runs/49115745052)：主实验32/32(553.14s)、紧凑回归1/1(26.70s)。mode24安装11471→11377A（省94A），同12正确产出故障前29432→29165A（净省267A，其中运行173A），七证据独立复验、真实发布、精确重放通过；第96步第二批Gas故障，失败Action712+VM123A、余0A，accepted=false。
- 新增mode25，以mode24为唯一对照：对11工具及三活动根做块内逆向use-def分析，从全部终结器操作数（含scope、yield反馈边）计算活跃集合，仅删除无用途的静态全定义操作（已验证常量、wrapping Add/Sub、Xor/And、Eq及Len）；保留所有潜在异常操作如Div/Mod、索引、解析、切片和图编辑，即使结果未使用。不跨块、不重排、不移除守卫或世界动作；逐图静态验证，体积不增且指令减少才采用，重建真实hash，保留mode0..24。固定30000A/256tick、原三真实初始标签、七证据复验、真实发布、24正确产出、精确重放及账本。实际节约/完整结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7b 首次完整资源内生命周期验收与 B39f.7c 边界复验
- [7b CI #49116932613](https://github.com/iFrankStudio/OCEE/actions/runs/49116932613) @150fd8e：主实验32/32(425.37s)、紧凑回归1/1(22.10s)。mode25从三真实初始标签开始，完整学习、六次学习评分、72/512位筛选、七独立证据复验、真实发布，两个12宽批次24/24正确，step97正常结束，返回24；安装11330A、响应48A、自主18513A，总29891A、剩109A；生产Action1428A+根VM181A、末尾内部69A，完整账本和精确重放。首次全学习臂在固定30000A/256tick内验收成功（seed129、prior ordinal1、三阶Add-last目标、固定夹具）。研究者设计的优化，不是个体自主发现；资源安全余度仅0.36%，不能据此提升G1/G2或宣称开放演化。
- 7c冻结：保留原mode0..25、原预算与所有历史断言。抽出原生命周期验证器，独立新test仅重跑已验收mode25：seed130/salt29及seed131/salt41各30000A，改变世界种子与真实生产原始输入序列，不改变训练标签、目标、学习/复验/发布语义；生产字节由研究者提供于根内，不宣称盲测。另固定原seed129/salt17，预算29891A与29890A一对，冻结预测前者24正确正常结束且恰好耗尽，后者Gas截尾且不得验收；新增失败Action+VM收费与余额独立核对。新种子/输入两臂探索性，成功或资源截尾均如实报告，不调参补救。固定256tick、真实24正确产出及全证据复验、账本、精确重放均不降级。实际结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7c 资源边界验收与 B39f.7d 运行时生产数据
- [7c CI #49122733346](https://github.com/iFrankStudio/OCEE/actions/runs/49122733346)：主实验33/33(683.25s)、紧凑回归1/1(31.31s)。seed130/salt29完整29898A、seed131/salt41完整29891A，均24正确、97tick、七证据复验、发布、重放；原seed129/salt17预算29891A恰好完整，29890A虽24正确但末尾内部VM只付68/69A，第97步Gas、余0、accepted=false。边界预测成立；仍同学习目标/证据，种子与生产数据联动变化，非独立学习泛化。
- 7d新增独立mode26两臂，seed129固定、salt17/41不同生产数据，不再把实际192B输入嵌入恢复根。原学习、挑战、恢复及优化组合保持，生产前在真实发布后由宿主模拟环境付费写入/self/b39-runtime-production-input；同根每批真实ReadBinary、成功码及193B反馈长度校验，再切出192B原数据构造原批次ABI。两臂断言三活动根实际hash完全相同，真实写入/读取/运行/账本/复验/逐项输出均独立核对，原mode0..25及边界实验不变。固定30000A/256tick，24正确且正常返回才算成功；额外读写及图安装成本可能使完整轨迹再次截尾，不调整资源或假装通过。该阶段仍由研究者规定生产序列与到达时机，同一actor宿主模拟供给，非外部真实任务市场、非自主结构优化。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7e 单次运行时输入快照（独立对照）
- 7d [CI #49124421689](https://github.com/iFrankStudio/OCEE/actions/runs/49124421689) 检查时仍运行，未取得mode26原生结论，不预设通过。
- 新增mode27独立测试，以mode26为对照，固定seed129/salt17或41、30000A/256tick。真实发布后宿主模拟同一actor付费写入192B数据，与mode26相同；改为在生产初始化时仅一次ReadBinary，完整状态/长度校验，真实192B快照作为VM continuation参数跨两次Exec携带，保留原批次ABI、24逐项核对及七独立复验。断言每次Exec前仅一次真实读、两数据臂三根hash一致；不允许宿主代填快照或缓存结果。完整计入安装、读写、根VM、工具调用和账本，保留mode26及所有旧对照，不为截尾调预算。此为静态单任务快照契约，不宣称适应生产中途输入变化；减少重复读不保证全费降低，快照携带可能增加VM成本。研究者设计，非个体自主优化。实际结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7d/7e 原生验收与 B39f.7f 生产中途输入版本干预
- [7d CI #49124421689](https://github.com/iFrankStudio/OCEE/actions/runs/49124421689)：主实验34/34(558.61s)、紧凑回归1/1(26.71s)。mode26两运行时192B输入salt17/41同三根hash，安装11367A、响应62A(含输入写14A)、自主18551A，合29980A/100tick/24正确/七证据复验/发布/精确重放，余20A。
- [7e CI #49124719931](https://github.com/iFrankStudio/OCEE/actions/runs/49124719931)：主实验35/35(666.12s)、紧凑回归1/1(30.94s)。mode27两输入同三根hash，安装11373A、响应62A、自主18519A，合29954A/99tick，余46A；真实输入读2→1，运行省32A抵消安装增6A，净省26A，均完整24正确、七证据复验与精确重放。尚未检验动态中途版本。
- 7f冻结：不改mode26/27任何根或工具，独立新增两臂同seed129/salt17、固定30000A/256tick，首个12正确产出后宿主以真实付费CAS expected_version=0 将192B输入换为salt41。两臂使用相同变更时机、原始数据及新数据；宿主预先独立确认第二批至少一个输出在两个版本间不同。预测mode26第二次ReadBinary返回新数据并逐项核对新版本后12前缀；mode27不重读，第二批仍逐项核对旧快照。两者分别称逐批新鲜度和单任务快照一致性，不把混合版本当成单版本24正确。完整计入CAS、读写、安装、运行、实际产出和精确重放；旧静态实验不变。资源余度极小，可能截尾，不改预算或追调。仍为研究者选择策略与模拟环境，非个体自主决策；实际结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7g 版本变化负对照与跨版本错误计量
- 7f [CI #49126868261](https://github.com/iFrankStudio/OCEE/actions/runs/49126868261) 本轮检查仍运行，未取得原生结论。保留原冻结动态内容干预与静态两臂，新增独立同内容CAS负对照（mode26/27、seed129、salt17→17、30000A/256tick）。仍在第12项产出后真实付费CAS expected_version=0，断言对象真实版本升至1，而192B内容完全不变；两臂仍需24逐项正确、精确账本及复演。根与工具不改。
- 同时对所有版本干预分别统计前/后12项在两个完整版本的独立oracle差异，以及实际已验证结果相对原始、修订完整输入的错误数。内容变化臂预测重复读相对原版错后半差异数、相对新版错前半差异数；快照臂对原版零错、对新版错全部差异数。同内容负对照两臂都应零错，区分版本号变化与语义变化；不得把逐批新鲜度误判成全任务一致性。记录CAS实际费用；截尾不计完整通过，保持预算。7g待原生，仍是研究者固定策略，非自主决策，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7g 编译修复
- [7g CI #49127543336](https://github.com/iFrankStudio/OCEE/actions/runs/49127543336) 编译阶段 E0382：Value::Bytes(result) 转移所有权后又访问result；主实验未执行，紧凑回归跳过，保留红色证据。不属于生命周期或策略实测失败。
- 仅修复实验宿主计量：解码真实VM返回的Value::Bytes为actual，先逐项断言actual==独立oracle，再从actual逐项计算原/修订版本错误数。不改根、工具、冻结矩阵、30000A/256tick和验收标准。7f CI #49126868261 查询时仍运行，7g修复结果待原生；G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7f 原生验收与 B39f.7h 未消费后缀干预
- [7f CI #49126868261](https://github.com/iFrankStudio/OCEE/actions/runs/49126868261)：主实验36/36(681.45s)、紧凑回归1/1(31.56s)。两臂首批12项均salt17，step98真实CAS费用14A；mode26后12项实际salt41、合29991A/101tick，mode27仍salt17、合29968A/100tick，两臂逐批正确、七证据复验、发布、正常结束及精确复演，余9/32A。mode26混合版本，不等同单版本一致。7g修复CI #49127756046 本轮仍运行，未取得原生结果。
- 7h新增独立后缀干预两臂，复用未改动的mode26/27根、seed129、30000A/256tick、初始salt17，首批后真实CAS只替换后96B为salt41对应内容，前96B完全保留。冻结独立oracle前12项差异0、后12项差异>0；若完整结束，mode26相对最终版本零错（无需重做已验证前缀），mode27相对原版零错、相对最终版本后半有差异。沿用7g真实VM输出跨版本错误计量、CAS计费与版本断言、24逐项核对及精确复演。仅改变实验供给形状，不向个体泄露差异范围、不更换策略、不改变世界计费。预算极紧，任何Gas截尾仍为未验收；本实验区分已消费依赖是否被修改，尚非个体自主判断。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7g 原生验收与 B39f.7i 依赖前缀识别
- [7g修复 CI #49127756046](https://github.com/iFrankStudio/OCEE/actions/runs/49127756046)：主实验37/37(455.96s)、紧凑回归1/1(20.13s)。内容干预两版本前/后各12项均不同；mode26相对原/新版错12/12，mode27错0/24，合29991/29968A。仅版本CAS(14A)两臂相对两版均零错，合29994/29968A。全24逐项正确（按各批契约）、正常结束、精确重放。7h CI #49128334861 查询仍运行，未取得原生结论。
- 7i独立原生依赖检测：冻结同一活动根、真实两次ReadBinary、中间由环境宿主进行一次付费CAS或不变。VM跨yield保留首次真实反馈，检查两次状态和193B长度，比较完整反馈及前96B，返回0=内容同、1=前缀同后缀变、2=已消费前缀变、MAX=非法长度；无宿主变化标签/版本号或预填答案。stable/version_only/suffix/prefix/full/invalid_length六臂，固定seed129/30000A/256tick，独立32tick观察界，真实读、CAS、安装、运行费用、账本、精确重放。前96B是由研究者指定的12项生产依赖上界；字节不同只表示可能失效，不等于实际语义错误；尚未执行生产或自动修复，不宣称完整生命周期验收，不改原有模式与世界规则。单独计量供后续判断集成成本，待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7j 字节依赖与语义失效反例
- 7h CI #49128334861、7i CI #49128809891 本轮初查仍运行，未取得结论。新增独立原生实验，固定12宽生产工具及既有局部CSE/DCE，三个先验描述(ordinal1/10/28)与混合编辑，比较原192B、交换内部字节1/2、修改第7字节三臂。交换严格保持全部24个8B边界的长度/XOR/首末特征，冻结预测实际24项输出完全相同，虽然已消费96B字节不同；边界修改只对ordinal1预注册至少一个前12项不同，其余探索性。
- 每次真实Action::Exec，逐项独立oracle校验、实际输出跨版本比较、记录前12/全部24差异及实际安装/执行费用、资源账本与精确重放。固定30000A/256tick，无额外资源；不改已有根、工具实现和世界规则，不向个体提供变化标签。本轮宿主触发工具，只验证保守字节失效判断存在语义假阳性，不声称自主语义分类、增量修复或完整生命周期集成。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-13 — B39f.7h/7i 原生验收与 B39f.7k 充分语义等价检测
- [7h CI #49128334861](https://github.com/iFrankStudio/OCEE/actions/runs/49128334861)：主38/38(604.35s)、紧凑1/1(29.21s)。仅后96B变更，前/后12项差异0/12；mode26相对原/最终版本错12/0，29996A余4；mode27错0/12，29968A余32。两臂正常结束、精确重放，证明未消费依赖变化可在特定任务中无重算完成最新结果。
- [7i CI #49128809891](https://github.com/iFrankStudio/OCEE/actions/runs/49128809891)：主39/39(475.65s)、紧凑1/1(20.26s)。六臂真实两读、同根2899B，安装204A；stable/version_only返回0、suffix返回1、prefix/full返回2、非法长度MAX，自主38/38/56/56/56/36A，CAS另14A（stable无），精确重放。7j CI #49129418770 查询时仍运行。
- 7k新增独立语义探针，保留7i字节判定为对照。仅当前固定四特征语法和12个8B前缀任务：真实两读、原始完整/前缀相等快路径保留；前96B不同时，对首字节、每个8B段XOR和末字节做有界12次实际VM比较。全部相等返回3（充分语义等价），否则2（可能失效，非证明结果必变）；固定长度保证Len相同，分段XOR相等推出累计XOR相同。原六臂加内部交换、跨段交换、首字节交换、边界字节交换四臂；独立宿主特征oracle预注册，真实CAS及读、费用、账本、精确重放。仅探针、30000A/256tick、32tick观察界，不接入完整生命周期，不改变原世界规则。语义依赖由研究者定义而非自主发现，可能有额外开销，实际结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7l 依赖驱动的实际增量生产修复
- 7j CI #49129418770、7k CI #49129894271 初查仍运行，不预设通过。7l独立生产根，不接入已验收全学习生命周期。使用固定已知10B描述及12宽真实解释工具，第一次真实读并执行前12项，保留真实结果与输入反馈；环境可在首批后付费CAS，第二次真实读并校验形状。字节依赖臂实际比较前96B：相等保留首批结果，否则真实重算首批；匹配强制重算臂无条件重算首批。两臂最后实际执行后12项并返回组合48B，独立oracle按第二次读取的完整版本核对24项，不接受混合版本。stable/version_only/suffix/full/interior五环境×两臂，原固定30000A/256tick、独立32tick上界、真实调用序列/账本/精确重放。前缀比较不依赖宿主变化标签；内部交换仍保守重算，暂不依赖未验收7k语义机制。记录全费与真实节省/负收益。固定描述和依赖上界由研究者提供，非自主发现、非全生命周期或持续环境更新保证。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7j/7k 原生验收与 B39f.7m 语义等价驱动的实际修复
- [7j CI #49129418770](https://github.com/iFrankStudio/OCEE/actions/runs/49129418770)：主40/40(389.45s)、紧凑1/1(17.74s)。ordinal1/10/28内字节交换均前12/全24零差异；同边界变更前12差异12/1/0、全24差异24/1/0，三规则每臂执行1428A、安装327A、三臂总4611A，精确重放。字节变不等于输出失效，充分特征不等也未必影响特定描述。
- [7k CI #49129894271](https://github.com/iFrankStudio/OCEE/actions/runs/49129894271)：主41/41(592.82s)、紧凑1/1(27.38s)。语义根4510B/安装304A（较字节根增100A）；十臂分类均正确，stable/version_only/suffix/prefix/full/invalid/interior/cross/first/last自主费38/38/56/61/61/36/302/73/61/81A，CAS另计，精确重放。内部交换语义检查比字节56A多246A，仍需完整生产经济性验证。7l CI #49130282638 初查运行中。
- 7m在7l字节依赖生产根上新增第三策略policy2（原0强制重算、1字节判定完全保留），前96B不同才走已验收7k充分语义等价检查。真实VM携带原始结果、新旧读取反馈，比较首字节和12段各8B XOR/末字节；若全部相同，直接执行后12项并复用首批，否则重算首批，仍返回第二次读取版本的完整48B真实结果。独立宿主特征oracle及实际Exec序列校验，stable/version_only/suffix/full/interior五臂，沿用7l同描述/工具/环境干预和32tick观察界/30000A/256tick；安装、CAS、运行费用全部计入，精确复演。预测内部交换2次Exec而非3次，净收益不预设；保留7l全部十轨迹并新增五轨迹。固定语法特征及策略由研究者设计，非自主依赖发现、未集成完整学习生命周期。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7l 原生验收与 B39f.7n 描述特化依赖修复
- [7l CI #49130282638](https://github.com/iFrankStudio/OCEE/actions/runs/49130282638)：主42/42(724.76s)、紧凑1/1(31.41s)。五环境两臂24/24最终版本正确、精确重放；强制重算全费3247/3261/3263/3261/3261A，字节复用2480/2494/2496/3292/3292A；前三少一次Exec净省767A，后两保守重算多31A。7m CI #49131575463 初查仍运行，未取得原生结论。
- 7n新增独立匹配policy2/3三描述×三干预18轨迹，旧15轨迹与根不变。宿主构造阶段从实际10B描述取基础两个特征及三个编辑特征并保守保留Len，静态移除未引用的首字节/分段XOR/末字节比较；不对代数抵消做推断，不改计算解释器、实际输入/结果或VM计价。内部交换、边界两字节同掩码翻转（保持XOR）、首两字节交换（保持XOR/末字节），独立宿主逐前缀相关特征oracle决定预期真实Exec序列，逐项验证最终24结果、安装/CAS/运行费用及精确复演。30000A/256tick，32tick观察界；仍为已知固定描述的研究者编译器特化，不声称个体运行时自主提取依赖，未集成完整学习生命周期。实际收益待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7o 运行时实际描述依赖提取
- 7m CI #49131575463、7n CI #49132016105 初查仍运行，不预设通过。新增独立模块b39_runtime_dependency.rs，避免继续扩张challenge_third。固定同一活动根，真实ReadBinary读取/self已发布B39_EXPANDED_RULE（实验宿主供给），检查反馈状态/11B长度、基础特征0..2、基础操作0..1、深度0..2、三编辑操作0..1及特征0..3，随后用实际五个特征字段查位权并OR，保守保留Len，返回4位依赖掩码；无宿主特征集合、无特定描述嵌入、无世界/VM新原语。非法或缺失返回MAX。
- 五合法描述（包含纯Len、重复特征、混合编辑与全特征）及八非法/缺失对照，共13轨迹；独立宿主oracle、同根hash、实际一次读、真实安装/运行费、账本与精确重放。固定30000A/256tick、32tick观察界。不修改7m/7n生产策略；本轮只是运行时提取已知描述语法的保守依赖，不分析任意程序或代数抵消，不宣称自主发现依赖算法、完整生命周期或自我改写。待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7m 原生验收与 B39f.7p 运行时掩码驱动的语义判定
- [7m CI #49131575463](https://github.com/iFrankStudio/OCEE/actions/runs/49131575463)：主43/43(473.78s)、紧凑1/1(20.20s)。原两策略十轨迹保留，语义臂五环境全24/24最终版本正确、精确重放。全费2582/2596/2598/3399/2842A；相对字节臂前三各增102A，全部变化增107A，内部交换少一次Exec净省450A。等价检测成本有条件回收，不能普遍优于字节判定。7n CI #49132016105、7o CI #49132568179 初查仍运行，不预设验收。
- 7p新增独立组合根：直接复用7o运行时读取/校验/生成掩码图，并将掩码通过真实VM边参数传给7k语义探针；实际读取发布规则一次、生产数据两次，完整/前缀相等快路径不变，前缀不同才根据掩码选择首字节、段XOR、末字节比较。四合法描述(ordinal1/10/28/0)×same/suffix/interior/boundary/first/cross六环境共24轨迹，同一根hash，宿主不传掩码或变化标签。独立逐前缀相关特征oracle预测0/1/2/3分类，实际CAS/读、安装/运行费、账本及精确复演。固定30000A/256tick，32tick观察界。此为已知有限描述语法的运行时保守依赖提取与判定，仍未执行修复生产或完整学习生命周期，不宣称任意程序自主分析；实际结果待CI，G0 GO/G1,G2 NO-GO。

### 2026-12-14 — B39f.7p 本地全特征对照（基于 f62c9c3）
- Windows 本地原版 s29_b39_depth_handoff_native_runtime_ 过滤测试 6/6 通过。7o 共 13 条，7p 共 24 条。7p 的 ordinal 1 和 10 同为掩码 11，原矩阵仅覆盖 3 种掩码。
- 在 7p 复用 7o 的 ordinal 53（掩码 15），检验首字节和末字节依赖同时启用时是否漏判。扩展后定向测试通过，5 个描述 × 6 种输入共 30 条均与独立特征判定一致、账本平衡且精确重放，原 24 条输出逐条不变。
- 53 的 same/suffix/interior/boundary/first/cross 分类依次为 0/1/3/2/2/2，总费依次为 821/853/1224/893/863/880 A。first 在掩码 11 下判等，boundary 在掩码 7 下判等，全特征下两者均检出变化。仅为有限语法分类验证，未测端到端修复收益。G0 GO，G1/G2 NO-GO。
- 本地复跑命令为 `cargo test -p ocee-world-kernel --lib s29_b39_depth_handoff_native_runtime_masked_dependency -- --nocapture`。

### 2026-12-14 — B39f.7q 运行时规则驱动的两批修复（基线 0cada2f）
- 检验仅依赖规则实际特征能否比逐字节判定省费。两臂都读取并验证一次发布规则，冻结该快照，读取两次生产输入，首批后按场景更新。策略 4 比较前 96B，策略 5 用 7p 掩码判断是否重算。使用同一批处理工具，未修改 VM 和世界内核。
- 首版图寄存器重名未通过验证，已分离编号。第二版字节臂也提取了无用掩码，最终去掉后该臂每条少 108 A，掩码臂输出和费用均未变。
- Windows 本地 RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib s29_b39_depth_handoff_native_runtime_masked_repair -- --nocapture。seed 129，30000 A/256 tick，观察界 32 tick。ordinal 1/28/0/53 × 稳定、后缀、全量、内部交换、边界、首字节 × 两臂共 48 条。每条 24 个最终输出、Exec 输入与次数、账本及精确重放通过。相关定向测试共 6/6。
- 每条独立安装。24 对中 9 对少一次 Exec，净省 74–269 A，另外 15 对多花 354–394 A。等权总费 79646→83548 A，其中自主运行 54910→50868 A，安装每条多 331 A。有限固定样本不支持普遍优势。下一步检验同一世界付费重启能否摊薄安装费。G0 GO，G1/G2 NO-GO。

### 2026-12-14 — B39f.7r 单次安装与六轮付费重启（基线 0f0e0f1）
- 假设同一根连续复用能抵消 7q 冷启动成本。沿用 7q 工具、种子、预算和输入顺序，每个规则与策略独立建世界，首轮安装，随后每轮按当前版本 CAS 复位输入并重写 /self/active（合计 20 A），从同一规则重读。宿主安排任务和重启，未直接清空 VM 状态。每轮最多 32 tick，六轮实际 56–60 tick，未跨 epoch。
- 本地 RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib masked_repair -- --nocapture 命中 7q/7r 两项。7q 的 48 条记录与上版逐条相同。7r 八个世界共 48 轮均通过 24 输出、调用、账本及重放检查，运行和更新费用逐条匹配冷启动。另三项既有修复对照通过。
- 按 ordinal 1/28/0/53，六轮总费（字节→掩码，A）14899→14586、14911→14428、14927→12904、14929→15030。合计 59666→56948（省 2718 A，4.56%），仅长度规则贡献 2023 A，剔除它仍省 695 A。全特征多花 101 A。累计差额按轮为 +1416/+1508/+1034/−839/−1779/−2718 A。
- 顺序敏感性只做账本推算。假定费用与顺序无关，四规则安装差合计 +1324 A，按上文顺序逐轮运行差 +92/+92/−474/−1873/−940/−939 A。枚举六场景的 720 种同步排列，累计差首次为负且此后保持负值的起始轮为第 1–5 轮，分别有 120/216/132/156/96 种。仅原顺序做过原生运行。下一步可用最晚回本顺序做原生反证，或检查规则跨轮变更。仍为预设任务，G0 GO，G1/G2 NO-GO。

### 2026-12-14 — B39f.7r 顺序反证（基线 433a518）
- 预期第四轮仍多花 94 A，第五轮首次持续回本。在 b39_measure_dependency_repair_matrix 的 Runtime/Resident 场景列表将 interior 从第 4 位移到末尾，其他顺序不变。沿用 7r 参数，执行 cargo test -p ocee-world-kernel --lib s29_b39_depth_handoff_native_resident_masked_repair -- --nocapture 后恢复原列表。
- 原生 8 世界 × 6 轮通过，累计差 +1416/+1508/+1034/+94/−845/−2718 A。按规则、策略、场景对齐的 48 条运行费、总费和调用次数均与原顺序一致。两种顺序实测支持账本预测，剩余 718 种未运行。下一问题是跨轮更换发布规则后，是否仍能避免使用失效依赖。

### 2026-12-14 — B39f.7s 跨轮换规则（基线 84ab8a9）
- 见 [规则切换协议](experiments/E001/DEV-B39-RULE-SWITCH.md)。Windows 本地 RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib cross_round_rules -- --nocapture。两臂各一次安装、八轮规则发布，seed 129，每世界 30000 A/256 tick，每轮上界 32 tick。
- 16/16 轮各 24 项输出、规则版本、实际调用参数及次数、账本和重放通过。同一根每轮重读规则。按上一轮依赖推算会漏算 3 次、多算 3 次（反事实，未执行旧掩码臂）。实测字节臂 24 Exec、21734 A、90 tick，掩码臂 20 Exec、19833 A、86 tick。净省 1901 A，限于特选变化序列。
- 每轮只使用一次读取的规则，尚未检验首批后发生更新时是否满足新规则。下一轮区分规则快照正确性与规则新鲜度。G0 GO，G1/G2 NO-GO。

### 2026-12-14 — B39f.7t 轮内规则过期对照（基线 1003439）
- 见 [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)。本地沿用 7s 预算和栈设置，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture。首次断言预计每次换公式都错 24 项，实测首例 23。交换后首字节为 48，长度 48 的前缀两式数值重合，修正两组双向切换的精确预期，保留首读规则 24/24 及所有执行断言。复跑 2/2 测试通过（含 7s）。
- 每臂四轮对首读快照均符合，对新规则分别有 23/23/24/0 项过期，合计 70/96。字节臂 9782 A，掩码臂 9592 A。即使输入与依赖集合不变，公式更换也会使 24 个值全部过期。下一轮验证再读完整描述并对变化重算。

### 2026-12-14 — B39f.7u 重验完整规则（基线 5c3efe3）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)与 7t 同预算，同命令 3/3 测试通过。第二次数据读取后追加付费规则读。相同描述返回原决策图，变化时重新验证语法，用新描述重算两批。只变更开发实验活动根。
- 两臂各 4 轮，按第二次规则读评分，过期项各从 70/96 降至 0/96。描述变化时 3 Exec，同内容重发且输入相同时 2 Exec。总费字节 9782→10983 A，掩码 9592→11414 A。两臂均 53 tick。未证明读数和规则为原子快照。下一轮检验不合法的中途更新和恢复。

### 2026-12-14 — B39f.7v 无效规则与恢复（基线 216ef8c）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)沿用 7s 预算和栈设置，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，本地 4/4 测试通过。新增两臂 × 截断/越界 × 轮内拒绝、入口拒绝、恢复共 12 段。
- 无效更新后均未再执行工具且返回空字节串。再次激活只读规则，恢复后每次 24/24 正确。含两次故障和恢复的总费字节 8485 A/54 tick，掩码 7674 A/52 tick。宿主负责修复发布内容。下一步检验两次读取之间出现写入时的组合一致性。

### 2026-12-14 — B39f.7w 分离读取的反例（基线 b171041）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)沿用 7s 预算和栈设置，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，5/5 测试通过，包含反例复现。
- 两臂均在第二次读数据之后先改数据（首字节 17→99），再改规则（长度→首字节），均生成与首字节规则及旧数据 17 匹配的 24 项结果。结果向量与真实存在过的三个组合均不同。字节 3864 A、掩码 4224 A，均 15 tick。这满足 7u 的两个独立读边界，却不能证明单一快照。下一轮用同一对象承载规则和输入。

### 2026-12-14 — B39f.7x 单对象发布（基线 fba890b）
- 见 [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，沿用 7s 预算和栈设置，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，6/6 通过。将发布单元改为 202B，VM 两次各读取一个完整对象并在内部切分，不增内核动作。7w 反例保留。
- 8 轮实测：第二次读前更新取完整新对，读后更新取完整旧对。等掩码换公式仍重算，仅无关数据变化时掩码臂复用首批。字节总 11099 A/37 tick，掩码 10903 A/36 tick。晚写场景的旧公式只用长度，单看结果无法区分旧规则配错数据（已有 Exec 入参断言）。下一轮用两种都依赖首字节的规则强化反例，并测失败写入。

### 2026-12-14 — B39f.7y 同版本写竞争（基线 5350cdc）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)沿用 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，本地 7/7 通过。新增两臂 × 放弃/重读重试四个独立世界。四种规则和数据组合的输出向量两两不同。
- 过期写均返回 Conflict，消耗一个 tick，动作扣费 0 A，版本和胜者数据不变。宿主通过成功写入回执取得版本，另付 20 A 读回并合并，四轮均保留首字节 99。字节总费 3839→3903 A，掩码 4202→4257 A，均 12→14 tick。差额还含新公式触发的验证和执行。重试决策仍由宿主给出。

### 2026-12-14 — B39f.7z VM 有界重试（基线 7e7e056）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)及 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，本地 8/8 通过。同一活动根接收真实冲突反馈，宿主仅初始化和注入竞争。
- 无竞争 3692 A/11 tick，一次竞争 3778 A/14 tick，均写入并生产 24/24。两次竞争 1938 A/11 tick，竞争者改规则 1874 A/9 tick，均保留胜者对象、零 Exec、返回空串。每次冲突写动作 0 A，但准备失败写的 VM 仍花 48 A。仅已知起始版本 0、固定编辑和一次重试。下一步用已有 /sys/self-object/ 元数据读消除版本猜测。

### 2026-12-14 — B39f.8a VM 实读对象版本（基线 ee98c31）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)及 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，本地 9/9 测试通过。新增 8 个独立世界，同一程序用 /sys/self-object/ 取得版本与内容，拒绝保留的 u32::MAX 版本。未改内核。
- 起始版本 0/3/7 无竞争总费 3987/4032/4092 A，首读后两次竞争写为 4263/4308/4368 A。扣除历史写费 0/45/105 A 后分别恒为 3987、4263 A。六次成功各生产 24/24，竞争时确实从 v 跳到 v+2 后以 v+2 写入。起始版本 7 的改规则和二次冲突对照保留胜者且无生产。相对 7z 无竞争多 295 A。下一步检查值恢复原样时是否仍识别冲突。

### 2026-12-14 — B39f.8b 内容相同而版本变化（基线 a51d3a8）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)沿用 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，10/10 通过。改用 CAS 前版本作为独立冲突判据，逐次核对失败不会改写版本或内容。
- 17→99→17 后两臂第一次写均正确冲突。猜测版本臂第二次仍冲突并退出（1938 A/11 tick），实读版本臂以版本 2 成功更新至 3，完成 24/24（4263 A/15 tick）。初始版本 7 的原样重写也触发重试并成功（含 105 A 预置共 4353 A/21 tick）。下一步检验成功写入后至生产读取前被替换的行为。

### 2026-12-14 — B39f.8c 发布回执与生产任务分离（基线 b571ed7）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)及 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，11/11 通过（含反例）。
- VM 发布成功后、首次生产读取前，分别覆盖规则或数据。两次均符合第二读快照 24/24，但与原发布任务分别相差 24/24、24/24。费用 4002/3999 A，均 12 tick。成功写回执不保证后续重读仍为同一任务。下一轮保留实际写入字节，采用明确的提交快照语义。

### 2026-12-14 — B39f.8d 绑定成功提交（基线 204074a）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)及 7s 参数，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，12/12 通过。新增 7 世界，活动根沿真实写入反馈保留完整候选，只让成功边进入生产。裁剪重新读取和修复路径。
- 五个成功样本各完成已提交任务 24/24，两个冲突终止样本零生产。成功后规则或数据被覆盖的两例均保留后继对象，并返回自己提交的答案（与最新答案均差 24 项）。两例均 3287 A/10 tick，原 8c 分别 4002/3999 A、12 tick。两种契约不同，费用差含安装，不能视为等价优化。下一步检验单次激活可否连续多轮提交和生产。

### 2026-12-14 — B39f.8e 单次激活跨四轮（基线 75d389b）
- 见 [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib four_round_vm -- --nocapture，本地 1/1。相同根、相同 seed 129，30000 A/256 tick，观察界共 32 tick。活动指针版本始终为 0，按 VM 有界循环自行交替两种预置表达式。
- 无干预 9633 A/21 tick，4 轮 96 个答案正确。数据竞争 9906 A/25 tick，含注入写 30 A；第二轮冲突重试，第三轮已成功发布后才遇新数据，各轮实际首字节 17/99/99/123，96 个答案正确。第三轮提交后被异规则取代时，第四轮保留竞争者、返回已有 72 项，8051 A/22 tick。均含安装 1439 A，逐 tick 重放一致。尚未验证中途恢复。

### 2026-12-14 — B39f.8f 跨轮快照恢复与集成复核（基线 8704fa6）
- [协议、结果索引和复跑命令](experiments/E001/DEV-B39-RULE-SWITCH.md)。在 8e 每个动作反馈待消费处及竞争写后重建实验世界，对照世界保持连续。无干预、数据竞争、异规则抢占分别恢复 16/20/17 次，共 53 次。三个世界与对照逐步一致，仍为 9633/9906/8051 A，21/25/22 tick，输出 96/96/72 项。未发现重复写入或重复执行。恢复为测试框架内存操作，没有模拟磁盘故障或计入世界费用。
- Windows 本地定向集成 20/20 通过（13 项本系列、7 项相关对照），7p/7q/7r 的 30/48/48 条历史输出逐条比较无差异。新增用例分别覆盖规则过期、非法输入、混读、冲突、任务归属、跨轮及恢复，未运行全量工作区。下一研究问题是有限预算下如何根据收益决定何时重试或退出。G0 GO，G1/G2 NO-GO，E001 未预注册。

### 2026-12-14 — B39f.8g 首次冲突后读取余额（基线 327ba56）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib budget_after_conflict -- --nocapture，1 项 4 世界通过。相同竞争下，3000 A 无条件重试会写入后耗尽，只完成首批。设定 2200 A 门槛的 VM 实读余额 1450 A，退出且不改写，余 1428 A。
- 5000 A 下两臂都生产 24/24，总费 3530→3604 A。计入读取后的判定和全部执行，后续实耗 2054 A。下一轮检验精确门槛与输入变化。固定门槛由研究者设定。

### 2026-12-14 — B39f.8h 门槛迁移反例（基线 908fd7e）
- cargo test -p ocee-world-kernel --lib budget_transfer -- --nocapture，1 项 6 世界符合预期。原序列 3603 A 退出，3604 A 刚好完成。但相同长度全 0 仅需 3549 A，全 255 需 3624 A。在 3604 A 下全 255 已写入，第二次执行时耗尽，未返回完整答案。测试通过包含对该失败的复现。
- 一次输入校准不足以给出通用界限。下一轮在重读数据之后再检查余额。

### 2026-12-14 — B39f.8i 延后预算判断（基线 1e05fea）
- cargo test -p ocee-world-kernel --lib budget_after_reread -- --nocapture，本地 1 项 4 世界通过。输入按原序列、全 0、全 255，读取余额后剩余成本为 1860/1861/1864 A，差距从 75 A 降至 4 A。3000 A 退出总费 1771 A，比 8g 早退多花 199 A。
- 下一轮固定 1864 A 门槛，测新输入和决策后的共享余额消耗。

### 2026-12-14 — B39f.8j 新输入和共享支出（基线 3e5ac2d）
- 见 [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，cargo test -p ocee-world-kernel --lib publisher::budget -- --nocapture，5/5 测试。4 种留出数据在 1863 A 均退出，1864 A 均完成，各余 1/1/3/3 A。保守阈值也会放弃一些可完成任务。
- 全 255 时余额恰为 1864 A，若读取后另花 3 A，仍会出现写后耗尽。固定预留额外 3 A 后，3629 A 退出、3632 A 完成。只覆盖有界支出。下一轮将预算选择接入跨轮交替。

### 2026-12-14 — B39f.8k 有限预算跨轮决策（基线 46a4c83）
- 见 [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，cargo test -p ocee-world-kernel --lib budget_across_rounds -- --nocapture。初版测试计数类型不匹配，显式 usize 后 4 个世界均通过。单次激活时初始预算 5786/5787/6237/12000 A 分别完成 1/1/2/4 轮，完整保留 24/24/48/96 个结果。
- 第二轮前 2149 A 直接退出，2150 A 启动但遇冲突，余额 1863 A 放弃重试；2600 A 遇冲突后仍有 2313 A，重试成功。第二种多花 287 A 却没有增加完成数。下一轮检验提高启动条件的机会成本。

### 2026-12-14 — B39f.8l 留足重试费的机会成本（基线 1a590cb）
- cargo test -p ocee-world-kernel --lib publisher::budget -- --nocapture，7/7 测试。5787 A 时第二轮余额 2150 A。高门槛两种环境都在注入竞争之前退出，完成 1 轮余 2129 A；低门槛遇竞争完成 1 轮余 1842 A（包含竞争写本身 15 A），无竞争完成 2 轮余 58 A。6024 A 时高门槛启动，冲突后恰余 2100 A，完成 2 轮余 8 A。
- 两种固定门槛各有代价。下一轮让同一 VM 根据上一轮是否曾重试来选择下一轮门槛。

### 2026-12-14 — B39f.8m 上一轮重试记忆（基线 1707a2b）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，cargo test -p ocee-world-kernel --lib budget_retry_memory -- --nocapture，7 世界通过。沿 VM 边保存一个 U32，依据实际经过的尝试路径更新，外部不传竞争标签。
- 对齐第二轮实读余额 2250 A，上轮无冲突则启动，无竞争完成两轮余 159 A，突发竞争只完成一轮余 1942 A；上轮有冲突则退出，只完成一轮余 2230 A。若环境转静，会错失一轮。另一次第一轮竞争、第二轮顺利后，第三轮 2250 A 又能启动并完成。门槛与切换法均预设。下一轮固定相同初始预算比较安装费与机会成本。

### 2026-12-14 — B39f.8n 等额预算对照（基线 5e2c7f7）
- [协议](experiments/E001/DEV-B39-RULE-SWITCH.md)，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，本地 22/22 通过。三个程序各在四种环境运行，每世界 6243 A。低门槛完成 7 份、余 2985 A，高门槛 6 份、余 5343 A，记忆组 6 份、余 5060 A。每份 24 项。高门槛在这四种环境与记忆组做出相同决定，合计少花 283 A。低门槛多获一份，净多花 2358 A。
- 第一轮竞争本身会降低第二轮余额，固定策略也能间接响应。下一轮对齐第二轮余额以隔离历史信息。

### 2026-12-14 — B39f.8o 第二轮配平（基线 70c584b）
- [协议与对照表](experiments/E001/DEV-B39-RULE-SWITCH.md)。Windows 本地 RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib b39_rule_switch -- --nocapture，23/23 通过，含 10 项预算测试。分开保护写后耗尽、门槛迁移、共享支出、跨轮退出与历史条件等风险。未跑完整工作区。
- 第二轮均剩 2250 A，环境保持时记忆组与低门槛各追加 1 份，记忆组合计多余 289 A；环境反转时记忆组没有追加任务，低门槛仍追加 1 份。此处不计先前费用。没有任务收益定价，不能宣称某策略普遍最优。下一问题是能否用实际结算收益和观测到的转移频率调整选择。G0 GO，G1/G2 NO-GO。

### 2026-12-14 — B39f.8p 托管收益驱动重试（基线 33bae8b）
- [协议](experiments/E001/DEV-B39-PAID-RETRY.md)，RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib paid_retry_learning -- --nocapture，本地 1 项 9 世界通过。复用可修正 FIFO 买方，主机预置未支付的占位。个体在核验后获得可支配 A，以相邻实读余额之比的整数商判盈亏。尚属单样本经验，价格和未来序列未给 VM。
- 恒高时经验策略完成 6 份，实收 3600 A，含初始化支出 1350 A，终值 5250 A。恒低时只结算一份，终值 2335 A，固定重试 1680 A，固定退出 2488 A。高转低时完成 4 份，终值 3661 A，比固定重试多 196 A。退出前已承担下一次查询和冲突成本。下一轮检查能否提前退出并容忍一次短暂亏损。

### 2026-12-14 — B39f.8q 短暂亏损与反转（基线 0cc41f5）
- [协议](experiments/E001/DEV-B39-PAID-RETRY.md)，cargo test -p ocee-world-kernel --lib b39_paid_retry -- --nocapture，2 项 24 世界通过。恒低时直接止损终值 2439 A，等两次损失才退出为 2283 A。一次低价随后恢复为 2439 对 4641 A；两次低价再恢复，两种策略均退出，固定重试则为 4060 A。高转低时直接止损 3765 A，相比 8p 延迟退出省 104 A。
- 损失次数没有区分大小。下一步比较基于实际累计净值的在线估计。

### 2026-12-14 — B39f.8r 按累计收益符号更新（基线 382e496）
- cargo test -p ocee-world-kernel --lib b39_paid_retry -- --nocapture，3 项 32 世界通过。相同程序初始观测 2610 A，前两单 180/5 结算后剩 2480 A，停止；600/5 后剩 2900 A，继续。后者若持续低价，第四单后才停止；前者若后续涨价，因 FIFO 放弃而看不到收益。两个相同前缀对照没有提前利用未来价格。
- 当前估计使用实际累计运行净收益，不含安装和退出微步骤。下一轮在相同收入下改变工作成本，排除仅依赖支付额。

### 2026-12-14 — B39f.8s 等收入异成本（基线 5d1a245）
- cargo test -p ocee-world-kernel --lib paid_retry_cost_transfer -- --nocapture，单根三世界通过。初始付费观测均 2608 A。同为 180 A/单，16 行两单后 2651 A，最终 6 单余 2708 A；64 行两单后 2507 A，退出余 2485 A。64 行改为 600 A/单则完成 6 单余 4796 A。差异来自实际读表和查找成本。小表虽有运行盈余但尚未收回安装成本。

### 2026-12-14 — B39f.8t 收入再投入（基线 9057166）
- [协议与修订记录](experiments/E001/DEV-B39-PAID-RETRY.md)。原 700 A 的未支付对照触发 InvalidCode（零信用字段省略）。保留旧有正支付基线，新根加缺字段保护，初始化增 116 A。修订后统一 850 A，cargo test -p ocee-world-kernel --lib paid_retry_liquidity -- --nocapture，三世界通过。
- 总报价均 3005 A。低价在前，收入 5 A，第二次余额不足 128 A，退出余 52 A。低价在末，收入 3005 A、总支出 1636 A、终值 2219 A。取消可修正契约时正确写入仍未获支付，正常退出余 152 A。下一轮检验在第二次查询前保留退出预算。

### 2026-12-14 — B39f.8u 根据实耗预留下一轮成本（基线 f9cbb79）
- [协议](experiments/E001/DEV-B39-PAID-RETRY.md)。首轮只按报价差校准，余额 290 而非 270 A，原因是 1 位和 3 位回执处理差 20 A。改按相同首单实际开销配平，cargo test -p ocee-world-kernel --lib paid_retry_forecast -- --nocapture，12 世界通过。
- 两种表首笔低价结算后均剩 270 A。预测策略用 16 行实测 106 A 加 144 A 预留，继续完成 6 单；64 行实测 178 A 加预留，提前退出余 244 A。未预测的 64 行版本晚一轮退出余 68 A。不同启动资金，不能把差值视为净收益。

### 2026-12-14 — B39f.8v 等额与规模突变（基线 4c244a2）
- cargo test -p ocee-world-kernel --lib paid_retry_size_reversal -- --nocapture，8 世界通过。各配对初始资金相同。小表保持时无预测/预测均 6 单，终值 2361/2268 A；小转大 6/1 单，2001/61 A；大表保持 6/1 单，2001/244 A；大转小 6/1 单，2361/244 A。
- 预测多出的部署和执行费挤压了启动资金，大表历史造成提前退出，小表历史又未能预见成本上升。8u 的局部节约没有转化成等额优势。下一轮区分部署成本和门槛决策。

### 2026-12-14 — B39f.8w 等成本消融（基线 03884a4）
- cargo test -p ocee-world-kernel --lib paid_retry_forecast_ablation -- --nocapture，补齐 Shadow 枚举后 8 世界通过。相同初始费用 553 A、前 3 次余额观测完全一致。大表保持时预测令余款 61→244 A，节省 183 A；大转小时 2268→244 A，损失 2024 A。首单小表时两策略结果相同。
- 只在两种大表起始场景间混合且以终值为目标，若缩表概率超过 183/2207（约 8.29%），此处预测早退的期望终值就低于等成本继续。该概率是条件分界，不是实测转移率。下一步评估额外付费观察。

### 2026-12-14 — B39f.8x 观察的部署代价（基线 2a78da7）
- cargo test -p ocee-world-kernel --lib paid_retry_inspection -- --nocapture，7 世界通过。额外观察程序启动 1134 A，首单后剩 300 A。稳定大表观察后退出余 233 A；转小表后完成六单余 2281 A。额外观察真实发生一次。
- 相同启动资金下，另两程序安装少花 40 A，余额足以直接继续。两环境均完成六单，分别余 1978 和 2338 A。此处额外观察不能抵消安装费。下一轮使用更紧预算检验局部优势范围。

### 2026-12-14 — B39f.8y 额外观察的预算窗口（基线 2465645）
- [协议](experiments/E001/DEV-B39-PAID-RETRY.md)，cargo test -p ocee-world-kernel --lib b39_paid_retry -- --nocapture，本地 10/10。1094 A 起步，大表不变时预测/额外观察/不提前拦截的终值为 274/193/90 A，缩表后为 274/2241/2298 A。缩表且余下单价 600 A 时，观察组启动 1091/1092 A 在第二次冲突分别余 127/128 A，结算 1/6 单。缩表但维持低价时只完成两单余 52 A。
- 观察策略可能在混合环境中有价值。下一步固定预算，检验对支付水平的敏感性。

### 2026-12-14 — B39f.8z 观察价值与留出报价（基线 37c90b8）
- [协议、结果和复跑命令](experiments/E001/DEV-B39-PAID-RETRY.md)。初始 1094 A、后五单各 600 A 时按终值估算，缩表概率约 3.96%–64.38% 之间额外观察优于另外两臂，限这两个端点的混合。留出 450/800 A 时，缩表权重 25%/50% 观察最优，75% 不拦截最优。320 A 时 25%/50% 提前退出最优，75% 不拦截最优。权重由研究者计算。
- 本地有偿实验及既有规则切换回归 34/34 通过，含本轮 11 项、100 次有偿环境运行（含校准与重复对照）及 9 条加权计算。全部 100 条导出账目独立复核一致。新增检查各自保护支付条件、亏损更新、流动性、变化环境与消融等不同风险。未跑全量工作区。尚未验证跨市场保留经验、由个体学习转移率或开放式演化。G0 GO，G1/G2 NO-GO。

### 2026-12-14 — B39f.9a 跨市场记忆（基线 da003ad）
- [协议](experiments/E001/DEV-B39-MARKETS.md)。RUST_MIN_STACK=16777216，cargo test -p ocee-world-kernel --lib market_memory -- --nocapture。14 个独立世界均正确结算并精确重放。程序每次写出 31B，宿主只搬运导出的字节，所有读写及安装计费。6 次观察、2 次变化记录正确，冷启动对照重置为 1/0。
- 付费验证价格 8 A。已有经验时全表查找总费 575 A，命中 492 A，未命中 611 A。一次验证总增量 36 A，命中避免 119 A。下一轮用实际成本建立 VM 内概率与期望收益判据。

### 2026-12-14 — B39f.9b 在线概率与验证价值（基线 223a86e，对应 9a 跨市场记忆）
- [协议](experiments/E001/DEV-B39-MARKETS.md)。cargo test -p ocee-world-kernel --lib market_probability -- --nocapture，96 市场通过。以连续变化数 c 和经验次数 n 估计变化概率 (c+1)/(n+1)。固定代价下若 119×(n−c)>36×(n+1)，VM 付费验证；否则查表。首单无记忆直接查表。
- 稳定、持续变化、先变后稳、先稳后变的学习组总费用为 4476/5129/4880/4952 A。始终查表均 4582 A，始终验证为 4001/4834/4358/4477 A。学习组在持续变化时跳过后五次验证，但稳定环境相同动作总费多 475 A，主要问题是每次安装和计算开销。

### 2026-12-14 — B39f.9c 近似判据（基线 2340859）
- [协议](experiments/E001/DEV-B39-MARKETS.md)。market_probability 两项通过，包括 128 个比较市场及 17 次边界回放。四条路径均与精确策略一致，成本 4070/4723/4474/4546 A，各省 406 A。持续变化仍比全查表贵 141 A。
- 5/16 处精确策略购买，近似策略放弃。固定价下的节省不能推及浮动价格。

### 2026-12-14 — B39f.9d 价格反馈（基线 88b7409）
- [协议](experiments/E001/DEV-B39-MARKETS.md)。market_price 64 市场通过。低价、高价、恢复、低价连续变化，固定阈值成本 4070/4854/4294/4723 A，自适应 4486/5084/5003/5129 A。高价只验证一次，减少六次昂贵动作仍未抵消装载与运行开销。
- 降价路径 SHHSSSSS，第五个市场起实际已降价，记忆停在 120。K 的取整还会在 K=1 时拒绝所有验证。下一步比较再探索的恢复和代价。

### 2026-12-14 — B39f.9e 再采样（基线 c4f5140）
- 同协议 market_price 96 个市场通过。Refresh 成本 4710/5400/5116/5454 A。恢复组 SHHHSSHH，第七市发现降价，第八市主动续买。比不探索多付 113 A；持续变化组还增加两次无益购买。
- 低价路径完全相同仍贵 224 A。下一步固定程序体积与图结构，隔离价格更新、变化经验和探索的作用。

### 2026-12-14 — B39f.9f 等体积消融（基线 01abe37）
- [协议](experiments/E001/DEV-B39-MARKETS.md)。market_price_ablation 128 市场通过，各组序列化长度、首单成本相等。低价全组 4756 A。恢复时重新探索相对关闭探索省 136 A（5162 vs 5298），但比冻结低价贵 182 A；持续高价比冻结省 94 A（5446 vs 5540）。
- 连续变化时参考变化计数省 89 A（5500 vs 5589），关闭探索又省 76 A。探索有条件地有益，不能通过只测恢复环境证明普遍优势。下一轮试让旧报价逐步失效。

### 2026-12-14 — B39f.9g 旧报价失效（基线 2305183）
- market_price 两项共 256 市场通过。Decay 四组 4578/5207/4933/5221 A，均低于固定间隔探索。恢复路径 SHHSSSHH，比 Adaptive 省 70 A，比 Refresh 省 183 A，净亏 133 A。持续变化路径 SMMSSSSS，仅两次验证。
- 持续高价比 Adaptive 贵 123 A，估价回归先验会错误复购。尚未检验价格和目标共同变化。

### 2026-12-14 — B39f.9h 混合序列（基线 3c40486）
- market_mixed 192 市场通过。稀变/频变 Brier 长期 0.19400、近三次 0.20578；上升/下降反转 0.28550、0.16215，长期预测输给常数 0.5。评分只涵盖四条人工路径各 11 次转移。
- Search 每组 6882 A，Compact 6736/7151/7212/6939 A，Adaptive 7523/7635/7523/7558 A，Decay 7592/7775/7830/7673 A。报价回归没能改善这组净收益。下一步检验近期预测的实际动作。

### 2026-12-14 — B39f.9i 短窗口上机（基线 a097187）
- market_mixed 240 市场通过。Recent 6830/7486/7134/6962 A。相对 Compact 多 94/335、少 78、多 23 A。上升反转后避免最后三次验证；下降反转后提前一次购买，仍未抵消成本。持续频变，一次重复就可重新触发验证，路径 SMMSSSMMHMMM。
- 短窗口预测改善不足以证明净收益改善。下一步隔离价格相位。

### 2026-12-14 — B39f.9j 价格相位（基线 c04a2fb）
- [复跑命令及限制](experiments/E001/DEV-B39-MARKETS.md)。定向回归 40 项通过，300 项过滤。跨市场模块 6 项共 799 次市场访问含逐 tick 重放。80 条成本路径导出至已忽略的 experiments/E001/local/B39-9j.csv。未跑工作区全量。
- 左移六位后，Compact 四组 6728/7127/7204/7071 A，Recent 6822/7602/7002/7086 A。两者路径不变，差额与实付价差完全一致。上升反转时短窗口优势从 78 扩大到 202 A。两组相位只有稀变时优于全查表。Decay 7584/7783/7822/7721 A，仍无净优势。
- 该平移将价格 96 与 64 对换，两者 K 都为 1，不能充分区分价格反馈。需要能跨越估值阈值的相位对照。

### 2026-12-14 — B39f.9k 首笔高价（基线 786d0f8）
- 更正 9j 的系数，96 对应 0、64 对应 1，均拒买。9j 命令改日志名为 B39-9k.log。40 项通过、300 项过滤，其中跨市场 943 次访问。左移三位后 Compact 6652/7159/7128/6927 A，Recent 6746/7510/7018/6942 A，Decay 7660/7859/7898/7712 A。
- Decay 四组均在付过 96 A 后下一次拒买，稀变组随后恢复。反应符合价格反馈，但净费均高于全查表。下一步对价格不影响动作的策略做全相位费用核算。

### 2026-12-14 — B39f.9l 全相位核算（基线 4a8d0d0）
- [协议与脚本](experiments/E001/DEV-B39-MARKETS.md)。96 个策略、序列及相位组合，其中 24 个费用与原生账本逐项一致，72 个为离线推算。两种策略稀变组各 12/12 优于全查表。频变和上升组均 0/12。下降组短窗口 0/12，长期计数在偏移 9/10/11 时预计省 55/11/19 A，其余不胜。
- 上述相位共享同一组价格，不能解释为独立胜率。下一步原生复验三个预测反例。

### 2026-12-14 — B39f.9m 原生复验（基线 113bd16）
- RUST_MIN_STACK=16777216，cargo test --offline --locked -p ocee-world-kernel --lib b39_markets -- --nocapture。6 项通过，334 项过滤，1015 次市场访问逐 tick 重放。重复执行 [9l 脚本](experiments/E001/DEV-B39-MARKETS.md) 的 24 项账本对照无差异。
- 原生 72 次新增访问证实偏移 9/10/11，Compact 6827/6871/6863 A，Search 均 6882 A；净得 373/329/337 对 318 A。相同动作因价格时点不同出现可核验的净收益反转。仅复验已筛选样本。
- 目前经验经宿主传递、每市重新安装。可进一步检验同一市场内多单分摊安装费时，个体能否从自己的查表和验证收据重新估计边际价值。

### 2026-12-14 — B39f.10a 实收实付账本（基线 625a4b3）
- [协议](experiments/E001/DEV-B39-LEDGER.md)。RUST_MIN_STACK=16777216，cargo test --offline --locked -p ocee-world-kernel --lib ledger_prices -- --nocapture。12 世界、72 笔原生交易通过。每单 300 A。VM 逐笔导出的整单扣费、入账与外部账本完全一致。安装 383 A，收尾 48 A。
- 16/64 行表费用 8 时学习组支出 1205/1272 A，全查表同图 1225/1657 A。费用 120 时学习组支出 1332/1692 A，比全查表多 107/35 A，均在一次验证后停买。首笔比后续直接查表便宜约 47 A，故 16 行低价组会额外查一次表。净优势需与不记账程序比较。

### 2026-12-14 — B39f.10b 摊销（基线 03c00d6）
- 同协议 ledger_batch 32 个世界、114 笔交易通过。1/2/4/8/12/20 单完整账本总支出 595/730/1000/1544/2092/3200 A，轻量直接查表 276/423/717/1305/1893/3069 A。逐单重装并冷启每次 595 A，20 次共 11900 A。
- 20 单时完整账本平均 160 A，仍比轻量方案总计贵 131 A。低价验证命中单价由 135 涨至 139 A。下一步压缩账本，保留实际发生的路线差异。

### 2026-12-14 — B39f.10c 压缩账本（基线 49d711c）
- ledger_margin 48 个世界 468 笔交易通过，退出时两路末次读费与审计一致。64 行低价稳定，5 单比 Lean 多花 13 A，第 6 单首次省 45 A，第 20 单省 857 A（2212 vs 3069）。不应把压缩账本回本外推到完整账本。
- 64 行时首次直接读取收据合计 47 A，验证 27 A，整单却是 161/89 A。读后处理在写入时收费，读费差显著低估真正节省。下一轮测试中价和写入 VM 扣费。

### 2026-12-14 — B39f.10d 补计读后计算（基线 d8d7046）
- ledger_settlement 16 世界、192 笔通过。12 单费率 8/40/80/120 时 Settled 1664/2016/2461/2546 A，Marginal 1500/2302/2342/2382 A，Ledger 2092/2489/2889/2974 A，Lean 都是 1893 A。
- 40 时读费估计 52 vs 59，补计提交 VM 费后路线 146 vs 106，修正选择累计节省 286 A，但仍比轻量查表贵 123 A。稳定命中实际每单多付 13 A 处理写入反馈。下一轮考察复用结算经验。

### 2026-12-14 — B39f.10e 复用命中成本（基线 2c2b9be）
- ledger_cache 22 世界 408 单通过，验证所有复用命中成本与本单实付相符。20 单稳定、费率 40 时 Cached 2968 A，Settled 3088 A，Lean 3069 A；12 单 Cached 1976 A 仍输给 Lean 的 1893 A。高价 120 时 Cached 4092 A，比 Settled 多付 114 A。
- 第四单变一次后两种学习策略都停买到结束，8 A 时 Cached 3932 A，比稳定多 1572 A。下一步利用直接查询重新发现稳定。

### 2026-12-14 — B39f.10f 重开验证（基线 bdeb09e）
- ledger_recovery 18 世界 360 单通过。低价时第四单变动后路径 SHHMSHHHHHHHHHHHHHHH，支出 2683 A，较 Cached 省 1249 A；前六单连续变动后支出 3023 A。稳定时额外开销 79 A。
- 40 A 周期变化组 4107 A，比 Cached 贵 79 A，全查表 3069 A。高价稳定仍仅探测一次。还需和无账本、始终验证的精简策略比较，以分辨收益来自学习还是复用。

### 2026-12-14 — B39f.10g 无账本验证对照（基线 a57ce96）
- ledger_controls 24 世界 480 笔。六环境等权平均费用 Lean 3069、BareVerify 2982.5、Cached 3578.67、Recover 3624 A，相对各环境最便宜者的最大差额分别为 1281/1412/1579/1306 A。无账本策略在六种环境分别取胜。
- 低价稳定时 BareVerify 1788 A，远低于 Cached 2360 A。先前和 Lean 相比的净收益包含复用，本组未证实学习胜过两种固定策略。下一步缩短校准期并降低决策和记账开销。

### 2026-12-14 — B39f.10h 少量校准（基线 4b44896）
- ledger_controls 38 世界 648 笔通过。Calibrate 仅解析第一笔写入的 VM 费，验证价取实际购买收据，后续若买则仍能看到同一固定价格。六组平均 2872.33 A，较 Lean、BareVerify 少 196.67、110.17 A，最大差额 387 A。每个单独环境仍有更好的固定策略。
- 16 行实测提交计算 45 A，价格 40 时仍验证，后续命中整单 113 A，直接查表只需 84 A；64 行费率 88 也有同类误判。代理量不能替代完整路线。

### 2026-12-14 — B39f.10i 迁移反例（基线 5372e4a）
- ledger_transfer 36 世界、576 笔通过。12 组等权平均 Lean 1905、BareVerify 2523、Calibrate 2196.75 A；相对组内最低支出的最大差额分别为 760/1852/594 A。小表分别为 1329/2379/1774 A，大表 2481/2667/2619.5 A。
- 冻结后的两笔校准降低最坏差额，但平均仍比直接查表贵 291.75 A。下一步在同等程序开销和相同首次探索下隔离使用账本信息的净效果。

### 2026-12-14 — B39f.10j 同图消融（基线 424da58）
- ledger_transfer 72 世界 1152 笔通过，账本及两种干预组的图大小、安装和头两单费用逐组一致。三组平均支出 2199.75/2708/2277.5 A，相对组内最低费用的最大差额 234/1578/825 A。
- 使用实际信号比付一次就停止平均省 77.75 A，比持续购买省 508.25 A。但在小表比停买贵 57.5 A。与不必探索的精简程序比较仍须计入全部开销。

### 2026-12-14 — B39f.10k 净回本（基线 db17fbc）
- ledger_payback 60 世界 840 笔通过。买方实际付 120 A、费率 8，24 单净额 Lean −777、BareVerify +792、Calibrate +562、Marginal +312、Ledger −880 A。全账本末单还亏 20 A；增加交易数无法消除单笔持续亏损。
- 费率 40 时仅 BareVerify 在 20 单首次观察到盈利 4 A，24 单盈利 56 A。Calibrate 末单虽赚 7 A，整批仍亏 174 A。下一步核验回本点邻域和突变影响。

### 2026-12-14 — B39f.10l 回本边界（基线 668c598）
- [复跑与核算](experiments/E001/DEV-B39-LEDGER.md) 9 项通过，340 项过滤，334 个世界 4499 笔交易，逐 tick 重放与 CSV 费用复算均通过。低价 8、实收 120 A，BareVerify 第 6/7 单净额 −18/+27、Calibrate 第 9/10 单 −23/+16、Marginal 第 13/14 单 −29/+2。中价 40 的 BareVerify 第 19/20 单 −9/+4。
- 第四单变一次，以上四组在原回本点净额变为 −86/−97/−887/−109 A，24 单时 +679/+449/−1347/−57 A。压缩账本失配后永久停买导致亏损扩大。下一步把恢复机制用于压缩账本，复核一次失配后的回本时间。

### 2026-12-14 — B39f.10m 压缩账本恢复（基线 138f03f）
- cargo test --offline --locked -p ocee-world-kernel --lib ledger_recheck -- --nocapture。10 世界 186 单通过。第四单突变使 BareVerify 回本从 7 推迟至 9 单、Calibrate 从 10 到 13 单。Recheck 先查表确认重复，再试买，24 单净得 23 A，对比 Marginal 的 −1347 A。
- 稳定组多付 87 A，周期变化亏损由 1347 缩至 785 A。回本余量很小，应检验变化位置的影响。

### 2026-12-14 — B39f.10n 单次变化时点（基线 5ffcd4b）
- 按[协议](experiments/E001/DEV-B39-LEDGER.md)分别复跑主组和恢复组，9+1 项通过，合计 390 个世界、5789 笔真实结算，逐 tick 重放及两份 CSV 费用复算通过。测试模块外未做全工作区回归。
- 第 2 至 21 单唯一变化时 Recheck 胜出，第 22/23/24 单反而少得 16/93/88 A。其第 2 至 23 单变化时净得均 23 A，末单变化净得 105 A。Marginal 在相同位置范围由亏 1501 到赚 193 A。下一步按实测分布核算恢复的期望收益。

### 2026-12-14 — B39f.10o 时点分布敏感性（基线 119fb90）
- [核算脚本](experiments/E001/DEV-B39-LEDGER.md) 在稳定损失 87 A 和实测 23 个位置上计算四组分布、五档概率，20 项符号复核通过。全部位置均匀时单次变化的批次概率门槛 11.33%，早段 7.10%，晚段 25.05%，末三单无正收益区域。
- 这是特定预算和两种压缩账本下的离线比较。个体没有预知批次概率。后续可检验跨批保留变化时点经验能否在未来批次选对是否部署恢复机制。

### 2026-12-14 — B39f.11a 跨批交接（基线 9868bbc）
- [协议](experiments/E001/DEV-B39-TIMING.md)。RUST_MIN_STACK=16777216，cargo test --offline --locked -p ocee-world-kernel --lib timing_handoff -- --nocapture，8 批 192 单通过。初次 B39-11a.log 的独立预期误把时点方向写反，按 10n 第 2 单增益 1524 A、每后移一单减 77 A 修正审计，VM 不变；B39-11a2.log 通过。
- 变化位置 4/无/无/24/22/2/23 时选择 MRRMMMR，净亏 3282 A。第 23 单变化的冷启动对照选择 M。稳定的恢复批仅余 60 A，较未附带学习代码少 165 A。下一轮隔离反转滞后和学习成本。

### 2026-12-14 — B39f.11b 反转（基线 2abebe2）
- timing_reversal 24 批 576 单通过。四格费用与原生长链逐项一致。每批一次变化，先早后晚 MRRRRRMM 净 −2308 A，先晚后早 MMMMMRRR 净 −2114 A。R 为启用恢复，M 为关闭。
- 同开销固定 M/R 净 −6212/−1136 A，精简固定 M/R 净 −4924/+184 A。学习的每批开销 M 161、R 165 A，大于晚变时禁用恢复可节省的 93 A，反转后仍有滞后。

### 2026-12-14 — B39f.11c 一位交接（基线 04209c6）
- timing_bit 20 批 480 单通过。先早后晚 MRRRRMMM 净 −1795 A，先晚后早 MMMMMRRR 净 −1698 A，分别较双批记忆少亏 513 和 416 A。默认恢复时连续两批早变 RR 净 −180 A，两批晚变 RM 净 −83 A。
- 计时成本 M/R 为 109/113 A，仍超过单次晚变可省的 93 A。即使下一次选择正确，每批重新计时也未必能回本。考虑让 VM 一次输出多批选择以分摊计时。

### 2026-12-14 — B39f.11d 四批规划（基线 87df50a）
- timing_itinerary 36 批 864 单通过。全晚变 300020002 净 +607 A，比始终 R 多 400 A，但低于始终 M 的 1044 A。全早变 311131113 净 −147 A。数字 0/1 为 M/R，2/3 为带观察的 M/R。
- 第五批从晚转早净 −1233 A，第六批突转 −5245 A。采样降低计时费也放大漏看早变的损失。下一步保护观察批并分离反转时点风险。

### 2026-12-14 — B39f.11e 保护重采样（基线 49aaf70）
- timing_protected 63 批 1512 单通过。全晚变由 +607 降至 +411 A。第五批反转由 −1233 变 +132 A，第六批反转由 −5245 变 −3978 A。保护时第二至四批反转分别 −4257/−2794/−1331 A。
- 固定恢复九批 +207 A。四批间隔仍可能连续错三批。下一轮核验更完整的路径集合及精简验证基线。

### 2026-12-14 — B39f.11f 全部早晚组合（基线 0a0eb88）
- timing_space 12 个原生批次、288 单通过。按 VM 实际计划与各独立批次成本组合出 512 条九批序列，复现全部 11 条已跑原生链总额。组合路径未重复计入批次数。
- 原计划胜固定 M/R/始终验证的序列数分别为 376/9/0，保护计划为 448/2/0。最差从 −9634 改善至 −8367 A。无账本始终验证在此低价、每批恰变一次的面板每批净赚 679 A。计时方案的胜负仅能说明恢复开关的价值，无法证明绝对优势。

### 2026-12-14 — B39f.11g 自身余额学习（基线 1f4e2c2）
- timing_balance 20 批 480 单通过。VM 不含收益表，实测早变 M/R 可用余额 1417/2783 A，晚变 2880/2783 A。六字节记忆按时点保留四格余额、最近 k 和下一模式。宿主只按选择位安装。
- 早晚早路径 MRRRRMMMMR 净 −4993 A，晚早晚 MRMMMRRRRM 净 −3530 A。已观测模式的排序与最终净额方向一致，但结算后还有 35 或 39 A，全部学习批实际亏损。下一轮比较混合记忆。

### 2026-12-14 — B39f.11h 分组消融（基线 81b16a7）
- timing_balance 40 批 960 单通过，程序体积和前四批费用配对一致。早晚早时分组较混合多亏 1071 A，晚早晚时分组少亏 101 A。时点记忆有助恢复偏好，但上一批的环境不能可靠预报下一批。
- 主要风险是先前晚变时学到的关闭恢复延续到早变，单个错误的代价超过若干次正确的节省。下一轮比较学完停记与持续付费。

### 2026-12-14 — B39f.11i 停止学习并部署（基线 3976769）
- timing_deploy 40 批 960 单通过。连续晚变时前两批 −158/−262 A，随后六批每批 +116 A，第 6 批累计转正，8 批净 +276 A。连续早变时虽选对恢复仍净 −1745 A。晚早早开头额外探索一批才结束学习。
- 两批晚变后转早时锁定关闭，余下每批亏 1347 A，总亏 8502 A。需要用廉价的自身亏损信号重新开启恢复。

### 2026-12-14 — B39f.11j 亏损撤回（基线 186c9e3）
- [复跑与核算](experiments/E001/DEV-B39-TIMING.md)。首次链接因运行中的 Windows 测试文件被占用而失败，释放后重跑通过。分三组（11-reg、11i、11j2）共 17+1+1 项通过，665 批 12389 单，逐批 CSV 重算一致。新退出组为 32 批 768 单。未跑工作区全量。
- 观察 M 稳定晚变时余额 3069，收尾后 3046；早变时 1606，收尾后 1583。亏损信号正确触发。第 3 批起持续早变时净额从 −8502 改善到 −1722 A；仅一次早变反而从 −1187 降至 −1722 A。全晚变时为 −144 A，监测成本每批 70 A。

### 2026-12-14 — B39f.11k 监测的价值边界（基线 9b1272d）
- [协议及脚本](experiments/E001/DEV-B39-TIMING.md)。64 种序列复算，4 条与原生撤回实跑一致；1001 个概率网格点通过。按每批独立变化时，亏损监测无法胜过两个固定选择的较优者。若仅有全程反转和全程不变，反转概率约 5.83% 至 8.75% 才能同时胜过校准后固定开或关，仍不能回本。
- 该区间没有传给个体，也不是实际市场概率。当前 24 单、价格与批次重置成本都固定，不能把命中时点推广为所有类型的变化。后续可在不同变化持续期下从实测转移学习是否保留监测。

### 2026-12-14 — B39f.12a 持续期估计（基线 93e9531）
- [协议](experiments/E001/DEV-B39-DURATION.md)。RUST_MIN_STACK=16777216，cargo test --offline --locked -p ocee-world-kernel --lib duration_counts -- --nocapture。16 批 384 单通过。交替与连续各含四次早变四次晚变，最终 L/E 持续期估计分别为 1/1 和 3/5 批。连续序列末段尚未退出。
- 每批监测增量 M 221、R 225 A。交替链净 −7080 A，连续链 −2691 A。估计正确不代表跟随上一状态的交易一定获利。下一步用响应滞后和实测成本确定续付判据。

### 2026-12-14 — B39f.12b 按持续期估值（基线 686396c）
- duration_renewal 四链 32 批、768 单通过。每条只观测第 1/2、4/5、7/8 批，未虚构空档转移，全部可选续费均拒绝。净额 −5681/−2755/−1005/−2755 A。比持续观测的 12a 交替链少亏 1399 A，但连续链多亏 64 A。不同图之间的比较包含计价成本。
- 新图实际测量增量 M 306、R 310 A。暂定 300 A 不足以精确反映开销，需校正并构造会主动续费的对照。

### 2026-12-14 — B39f.12c 持续期改变购买（基线 f97f8a7）
- duration_value 三条链、两组共 48 批 1152 单通过。早变持续期估计 2 与 1 时，第五批同为 L 且 D_L=2，前者选择加购第六批，后者跳过。安装体积相同，监测增量 M/R 306/310 A。
- EEEELEEE 主动续费相对最低采样少亏 1370 A（−3042 对 −4412）。ELEELEEE 无增益；EEEELELL 反而多亏 190 A。八批内两组观测次数相同，收益来自调整观测时点。下一轮穷举检查选择偏差。

### 2026-12-14 — B39f.12d 决策空间（基线 4cfd9e1）
- duration_space 隔离执行通过，复现 12c 六条原生链路径、终值和记忆。256 条八批序列中主动加购相对最低采样胜 18、平 232、负 6，从未胜固定 R。按切换概率 0/0.1/0.25/0.5/0.75/1 加权，平均增量 0/1.481/14.149/49.883/68.999/0 A。不是额外原生市场。
- 12b 的收益基准是继续沿用旧动作，忽略了无需计时的安全选择。下一轮独立估算主动付费的价值上界与部署成本。

### 2026-12-14 — B39f.12e 付费上界（基线 cc989e4）
- duration_bound 10 批 240 单通过。早/晚变 M 净 −1347/+116 A，R 都是 +23 A，始终验证都是 +679 A。监测 M/R 增量 306/310 A。一次监测若只影响下一次选择，即使能完美预测，也不及直接采用 R；至少四批晚变的节省才能抵一次监测成本。
- 12b 的续费改善是相对沿用旧动作，不等于全面优于免费固定方案。下一轮在真实验证价格跨批变化时检验持续期学习。

### 2026-12-14 — B39f.12f 真实验证价（基线 d849546）
- duration_price 13 批 312 单通过。Lean 两价费用均 3657 A，BareVerify 低/高价 2201/4777 A。VM 监测每批另花 215 A，两价净额 +464/−2112 A，最后一单失配仍保留正确的实付价格。CCCHHHHC 计数 2/1/1/3，估计 C/H 持续 2/3 批。
- 此时观察伴随真实付费验证，选择不监测意味着改为整批直接查表。下一轮按实际价差和状态持续期决定是否续买及暂停多久。

### 2026-12-14 — B39f.12g 自选暂停期（基线 d1bdeae）
- duration_pause 48 批 1152 单通过。HHHHCCCC 两种规则的路径为 HH--CCCC 和 HH-HC-CC，净 −4588/−7164 A；全高价 −12000/−14892 A；全低价均 +2824 A。每次额外计量实付 326 A。
- 以上节省相对同图固定暂停一批，未胜所有固定策略。300 A 估价偏低。下一轮在后验预测恰落两价间的历史上隔离价格校准效应。

### 2026-12-14 — B39f.12h 校准与全组合（基线 5fc7301）
- duration_calibrated 和 duration_price_space 通过。原生 44 批 1056 单。首次测试把第 5 批实际价格当成已观测值，日志 B39-12h.log 保留；修正期望并加强转移断言，B39-12h2.log 通过。回单历史 CCCH-HCCHCCHC 预测收益 311.11 A，改用 326 A 后第 14 批不买，净额由 −9068 改善至 −7622 A。
- 256 条价格组合的隔离重放，相对固定暂停胜/平/负 50/168/38；胜 Lean 88 条、胜全验证 51 条。对称独立价格下均值 −7118.33 A，不及全验证 −4872 A。每批都买 23 次才在末尾更新的方式会放大高价损失，下一轮引入单次试价。

### 2026-12-14 — B39f.12i 提前停止高价购买（基线 80a4444）
- duration_probe 6 批 144 单通过。实测低价验证 23 次，高价仅 1 次。无监测 Calibrate 两价总费为 2431/4080 A（净 +449/−1200 A），计数 2587/4236 A，完整决策 2697/4346 A。完整图相对 Lean 低价省 960、高价多付 689 A。高价时比持续验证监测少付 757 A。
- 下一轮应以试价路线的实际盈亏估计续费，并用不计时的试价策略作强对照。

### 2026-12-14 — B39f.12j 按试价损益续费（基线 fce58c4）
- duration_exposure 通过，B39-12j.log。32 批原生执行。HHHHCCCC 自适应 HH--CCCC 净 −3754，对照 HH-HCCCC −4443。CHHCCCHH 自适应 CHH--CH- −6363，对照 CHH-CCH- −5403。
- 256 条等权八批隔离 VM 投影，按自适应、固定暂停、查表、全验证、无计时试价顺序，平均净值 -5370.18、-5300.32、-6216.00、-4872.00、-3004.00 A，最差 −9390、−10350、−6216、−15176、−9600 A。自适应对固定暂停 46 胜 144 平 66 负，对无计时试价仅 2 胜。长暂停限制高价暴露也容易错过低价。

### 2026-12-14 — B39f.12k 按环境持续性复算（基线 75e2dbb）
- 复用 12j 隔离投影，首批等概率、对称切换。q=0.1 自适应比固定暂停多 328.55 A，q=0.5 少 69.87 A，q=0.8 多 12.38 A。八个切换次数层相对无记忆试价均亏，混合也亏。具体权重、根区间、核算命令见 DEV-B39-DURATION.md。
- B39-12-all.log 11 项定向通过，逐批导出 B39-12-all.csv，249 批 5976 单费用重算一致。原生与 VM 投影分计。

### 2026-12-14 — B39f.12l 采样时点反例（基线 614cb51）
- duration_phase 通过，B39-12l.log 共 32 批。HHCCHHCC 上 HH--HH-- 对 HH-CH-CC，净 −8972 对 −5403 A，恰好漏掉所有低价。HHCHHCCC 上 HH--HCCC 对 HH-HH-CC，净 −5403 对 −7052 A。真实转移直方图相同，实付观测截然不同。

### 2026-12-14 — B39f.12m 放弃强制相邻观测（基线 4018faf）
- duration_optional 通过，B39-12m.log。原生 32 批。全高价 HH--HH-- 和 HH--H--H 都是 −8972 A，未能省钱。HHHHHCCC 上取消配对从 −5403 降至 −7323 A，漏掉两个低价。
- 同价图 256 条隔离投影取消配对后 42 胜 160 平 54 负，合计 −14092 A，有效相邻样本从 1142 降为 966。下一步从同一观察历史估算配对的跨批价值。

### 2026-12-14 — B39f.12n 从同一账本预测三批配对价值（基线 4436aa1）
- 32 条隔离 VM 路径，HH--H 后八种未来均不受两批隐藏价格影响。按后验均值预测单步 −139.33 A，固定矩阵预测三批 −62.35 A，对转移概率的不确定性积分则 +62.85 A。对称 q=0.1/0.5/0.75 预期 −91.63/+135.50/+357.84 A。正负号取决于预测模型，不把积分结果当成环境实测。

### 2026-12-14 — B39f.12o 基于计数的配对退出（基线 6b4369b）
- B39-12o.log 多个筛选词位置不对，未启动测试。修正命令后 B39-12o2.log 的 duration_evidence、duration_optional、duration_phase 均通过，116 批含 64 批复测。高价持续 13 批节省 689 A，末三批低价错失 2880 A。两臂每次计量成本相同。
- HH--HH---H 后八种未来，与强制购买相比，新规则按仅使用相邻计数的更新模型预计多 191.58 A。实际会停三批，原两批近似值 14.70 A 不宜直接用于定价。

### 2026-12-14 — B39f.12p 暂停端点也是证据（基线 2876b14）
- 288 条隐路径与未来的联合加权，质量核对通过。HH--H 后下一批低价概率 25.89%，配对相对暂停 −12.91 A，翻转 12n 的 +62.85。HH--HH---H 后低价概率 16.67%，配对 −404.57 A，方向与 12o 一致。
- 仅在假设平稳、先验均匀的离线模型中成立。两端同为高价也可能中途转低，不能把未观测批次填成高价。

### 2026-12-14 — B39f.12q 先验敏感性（基线 8eef9f9）
- 6 个等均值先验均核对概率质量。HH--H 的配对净差在 α=1 与 2 之间变号，更长历史在 4 与 8 之间变号。证据尚不足以在未知市场中固定通用阈值。
- 12k 和 12o 两次分组验证共 14 项，B39-12-q.csv 合并复核 365 批 8760 单无差额。未跑全工作区。

### 2026-12-14 — B39f.13a 跨市场持续期先验（基线 95f5ae0）
- transfer_receipts 通过，B39-13a.log 原生 26 批。HH、CC 与 HC、CH 各实付四批，净均 −2566 A。新市场首批 H 后，前者估 3 批暂停两批，后者估 1 批续费，冷启动估 2 批续费。
- HHH 部署净值依次 −3020、−4398、−3709 A，HCC 则 −3020、−2060、−1100 A。训练结果可复用，也会误导。训练样本在这些对照中已经交易，不可把额外购买训练样本当作免费。

### 2026-12-14 — B39f.13b 留出市场转移误差（基线 897c77f）
- transfer_space 隔离 VM 通过，B39-13b.log。128 条路径，三种记忆对照。q=r=0.1 全迁移、清零、仅最近的留出 Brier 为 0.1871、0.25、0.2106，部署净值 −1565.49、−1688.66、−1610.49 A。r 改 0.9 后全迁移 0.3604，比清零多亏 305.75 A。
- 对称等初始模型下 q=r=0.1 全迁移含训练 −4033.44，冷启动 −4254.66，无记忆试价 −2628.50 A。预测改善不等于记忆本身回本。

### 2026-12-14 — B39f.13c 计量费的约束（基线 038e2a5）
- 128 条路径全期核账一致。若总批数 n、漏过高低价各 h、c，净差为 689h−960c−266n，须 h/n>266/689+960c/(689n)。仅全高价以三次跳过领先试价 205 A，但仍比纯查表少 2756 A。七批无一同时胜两者。

### 2026-12-14 — B39f.13d 延长留出（基线 ecc56cb）
- B39-13d.log 两项通过，原生 40 批。隔离 VM 在 8、9、10 批同时胜全查表和无记忆试价的条数分别为 0/256、0/512、3/1024。十批中 CHCHCHCHCH、CHCHHHHHCH、CHCHCHHHHH 各领先无记忆试价 96 A，也胜全验证。均仍亏损。
- 原生交替与留出反相的迁移净值 −3659、−4348，比各自清零均高 1378 A，但反相已落后无记忆试价 593 A。

### 2026-12-14 — B39f.13e 漏采与复查（基线 0fff4c3）
- B39-13e.log，transfer_blind_spot 通过。八条 C?C?C? 留出在不复查时均见 C-C-C-，末次记忆完全相同，净 −1782 A。原生 24 批中，全低复查得 +138，交替复查得 −2471，差额 +1920 或 −689。
- 八条等权复查共 +1626 A。第五批事先限定为低价，不能以这组条件收益直接决定第三批是否续费。

### 2026-12-14 — B39f.13f 相邻复查的条件价值（基线 8cf282c）
- B39-13f.log 模块 6 项通过。原生 122 批 2928 单，B39-13f.csv 重算无差额。隔离 VM 的 96 个续费分支按共享均匀翻转率积分，质量 1/3 和 6/35。
- 从 C-C 起，训练见一次与两次 CH 时，下批低价概率 30.00% 和 18.06%。恢复配对相对不配对的余下三批净差为 −194.30、−422.63 A。证据规则在前者买，后者不买，只避免第二组损失。均为条件期望，非对整个训练过程的盈利证明。

### 2026-12-14 — B39f.13g 留出重抽使价值翻转（基线 ab5d545）
- 13f 的 96 个分支共享权重与独立顺序预测实现逐条相同。若第三市场重新抽取转移率，配对净差转正。对称模型一条 CH 时，重抽先验超过 37.24% 值得复查，两条时须超过 83.08%。两行独立时临界值为 3.81%、57.34%。不向个体泄露重抽标签。

### 2026-12-14 — B39f.13h 学会信任旧经验要花多少（基线 3597237）
- 离线二项求和。8 对历史时，k=1 一致次数 0–5 买，6–8 不买；k=2 仅 0–2 买。相对无历史分别提高 21.82、2.17 A，完美类型信息上界分别为 97.15、45.12 A。
- 若额外监测八对花 8512 A，按两种条件平均提升折算约 391、3932 次。既有记录复用与专门购买须分开。此处未计推断开销，不能承诺回本期。

### 2026-12-14 — B39f.13i 按历史结果决定是否继续取样（基线 566ae49）
- 两种设计各五档任务数，离线逆推不劣于最优固定样本量，含预期开销不超完美信息上界。k=1 且 N=1000，最优固定不买，动态策略平均买 4.81 对，净提升 2354.86 A。N=100 时都不买。
- k=2 直到 N=5000 的所测档位都不额外购买，N=10000 时平均 6.64 对，净提升 2363.74 A。上述为相对不采样的预期差，不是绝对盈利或原生 VM 已实现的停止策略。

### 2026-12-14 — B39f.13j 实付序贯取样（基线 38932eb）
- sampling_stop 通过，B39-13j.log。30 个继续节点×16 种价格组合，VM 与规划表一致。原生 CCCH 一对后输出 1，连续 CHCH 五对后输出 0。24 批每对实付增量 548 A，决策表 424 字节。按实价重算有 41 个继续节点，原编码需要 289 个状态，超出单字节；下一步改编码。

### 2026-12-14 — B39f.13k 按固定批次位置压缩（基线 20c062c）
- B39-13k.log 原生 8 批，41 个节点各 16 种价格串通过。新表 207 字节，前三批增量 47 A，第四批 93 A，每对共 234 A。CCCH 首对后仍采样，与高价规划不同。按新实价求解会有 51 个节点。

### 2026-12-14 — B39f.13l 单字节边界（基线 f2acc6e）
- B39-13l.log，sampling_compact 通过。原生 16 批含旧表复测。新表 257 项共 816 个输入，最大持久状态 255，最后下标 256 成功取值。实价 244 A，比 207 项多 10 A。

### 2026-12-14 — B39f.13m 校准到部署（基线 ffc1fbf）
- B39-13m.log 模块 9 项通过，242 批 5808 单复算一致。实价 244 A 规划表不变。连续 CCCH 四对后停止取样并配对，连续 CHCH 八对后停止且不配对。增量样本费分别 976、1952 A。两臂后续训练均 −1877。全低价部署 +138 对 −1782，交替 −2471 对 −1782。
- 13i 仅在指定前缀上计算的千任务预计增益 9073.47 A，平均 11.16 对。实际按部署前选择的完整程序执行，还须检验其他前缀上的收益。

### 2026-12-14 — B39f.13n 校准目标的范围偏差（基线 6972cf0）
- B39-13n.log，sampling_scope 通过。128 个三市场组合。共享型、重抽型整体配对净差 −70.3881、+96.1139 A，局部项仅 −64.7667、+109.1667 A。旧规则实际配对率 44.95%、88.95%，千次模型相对最优固定配对提升 11341.66 A，已扣取样增量。不能用局部 9073.47 代表完整程序。
- 直接重算需要 53 节点，超过现有编码可用的 51 节点。两型不配对净值 −3200.50、−3543.76 A，无记忆试价均 −841.77 A，监测仍明显落后。

### 2026-12-14 — B39f.13o 放弃计量的外部选项（基线 84f47aa）
- B39-13o.log 两项通过，原生两批重新验证试价成本。无记忆试价 −841.77 A，始终验证 −1539.07 A，查表 −7770 A。两种类型、两种监测策略都要每次返还 296.84 至 345.79 A 才打平，超过全部 266 A。
- 冻结规则时两种类型都应选无记忆试价，故仅为区分类型支付样本费的价值为零。这是部署前候选集的离线比较，尚未重算免计费后的购买门槛。

### 2026-12-14 — B39f.13p 费率变化后重定价（基线 3120708）
- B39-13p.log，sampling_reprice 通过。5 档费用、128 种价格、两臂。重定价后零费共享型相对试价差 −0.875、−9.477 A，重抽型 −342.31、−185.22 A。266 A 档四个结果均与 13n 一致。没有证明更好的策略也无法利用信息。

### 2026-12-14 — B39f.13q 有限期信息价值（基线 4a50df4）
- B39-13q.log，sampling_information 通过。三种先验下知道每市首批低价的免观测基线 −151.77 A。共享、各半、重抽时免费试价留存的最优增益 90.57、62.58、44.73 A，单次整数费至多 25、14、14 A。47 A 时已全不买。
- 该上界依赖固定十批、四动作、首批低价、均匀转移先验与不收费的推断，不表示所有环境中监测都无价值。

### 2026-12-14 — B39f.13r 一字节报价（基线 d9f9ec4）
- B39-13r.log，sampling_export 通过。四批原生验证，C/H 如实输出 8/120，交易路径不变。安装从 279 到 284，尾费从 6 到 9，总增量 8 A。低于 13q 的 14–25 A，但还未支付决策费用。

### 2026-12-14 — B39f.13s 一字节后继选择（基线 4905dcb）
- B39-13s.log，sampling_select 通过，4 批原生。低高价及两种后继表次序均按 VM 输出，实付增量均 22 A。进入对称共享模型的可行费用区间，仍高于重抽和等概率混合上界。

### 2026-12-14 — B39f.13t 低成本分支的正收益区间（基线 06c17a3）
- B39-13t.log，sampling_tree 通过。22 种原生动作价格组合，再串跑两链 20 批，净 +5782、−2329 A。缓存复算 128 种七位序列，共享模型均值 −140.0167 A，平均 3.3667 次付费，匹配动态规划。比同样使用首批 C 的免观测 −151.7667 A 提升 11.75 A。
- 重抽时原树 −237.4556 A，落后 85.6889 A。收益依赖共享性，仍是负净值。起始状态、决策段和市场模型预先给定，个体只按实付报价选择段。

### 2026-12-14 — B39f.13u 重抽概率阈值（基线 d7960f3）
- 后验重抽概率低于 12.05884% 才启用整棵树。已有 8 对历史需全一致，16 对需至少 13 对一致。244 A/对、16 对上限、初始两型等权下，未来 1000 次不主动采样。二分得首个正值 2925 次，仅 +0.28 A。10000 次预计 +3103.76 A。
- 以上仅比较 13t 整树与不观测，重定价前的离线预算估算，不是市场普遍门槛。

### 2026-12-14 — B39f.13v 个体按历史决定启用监测（基线 f211b6f）
- B39-13v.log 11 项通过。连同 B39-13f.log 的六项，共 370 批 8880 单，B39-13-all.csv 逐笔费用复核一致。N=1000 初始决策直接不买。N=10000 的程序每对实付 238 A。CCCH 两对后停止且不监测，CHCH 十二对后停止且监测。全低价部署分别 +5180、+5782 A，相对不取样不监测还要扣除 476、2856 A，单次增量 −476、−2254 A。
- N 是程序预设的机会数量，未实际运行一万次。校准和部署用不同市场，各批独立重启资金。

### 2026-12-14 — B39f.13w 旧经验失效（基线 d42d34c）
- 离线前向传播。初始共享或重抽下选择监测概率分别 15.54%、0.98%，平均增量采样费 1763.86 A。万次任务无切换预计提升 3148.23 A，校准后潜在类型切换概率超过 4.44% 转负。5% 时 −397.13 A。
- 如提供已知风险，按 244 A 保守报价重新规划，5% 时预计 +71.43 A，10% 时直接拒付。风险本身未由个体学得，不能据此宣称长期稳定获利。

### 2026-12-14 — B39f.14a 跨期观测（基线 41012ed）
- B39-14a.log，staleness_receipts 通过。16 种先前计数×256 个输入，缓存 480 种不同 VM 调用。两段原生共 16 批，第一次不一致、第二次一致，累计为 1。每段比无记忆试价多付 410 A。跨期不一致的概率为 (17+ε)/36，无法直接视为类型切换。

### 2026-12-14 — B39f.14b 短历史不足（基线 2c67e8a）
- 16 段的后验风险均值范围 4.789%–5.234%，最有利的记录仍高于 13w 的 4.44% 门槛，整套监测在此先验下都不启用。1024 段离线模拟下预期增益仅 15.33 A，未计买历史的费用。修正尾部概率下溢后重算，见 DEV-B39-STALE。
- 完美识别风险的期望提升不超过 1574.11 A，四段原生采样的增量已达 1640 A。限制于两种候选政策，历史复用与专门付费必须分开。

### 2026-12-14 — B39f.14c 收据分组（基线 516d083）
- 固定 128 张收据，五种分组均未跨过启用门槛。固定 16 段，m=4、8、16 时最高可接受不一致段数分别 0、3、4；既有记录的预计增益 0.00069、1.31、25.47 A。m=8 两个候选模型分类不同率分别 0.423058、0.437352，启用概率约 4.01%。
- 先分类再比较会丢弃部分证据，不能由这组结果断定其他编码也无法获益。

### 2026-12-14 — B39f.14d 旧记录控制后续采样（基线 09a2327）
- staleness_decision 通过，B39-14d.log。四条 1024 批隔离历史含全一致与全不一致。3 次不一致时后验均值 4.4363%，输出开启；4 次时 4.5807%，输出放弃。编译时按两个风险假设生成表，VM 只更新一字节充分用于动作的状态，超过 3 次不一致即饱和，精确后验仅用于离线解释。
- 10 批原生测费，累加 47 A，查表 100 A，整段历史无提前停时推算 61696 A，远大于对应的免费历史增益 1.31 A。

### 2026-12-14 — B39f.14e 单阈值压缩（基线 b3f7d88）
- 81 种跨期计数联合质量在两种风险下分别为 1。以似然比 ≥0.983413467788 标记，16 段最多 7 次标记时买入。等先验下启用概率 2.49%，期望增益 1.488 A，较先前 1.314 A 只略升。此处未把新表部署到 VM。

### 2026-12-14 — B39f.14f 完整计数的价值界（基线 75a647d）
- B39-14f.log 三项通过。网格向外取整，4、8、16 段的免费历史增益分别约 0.005、0.628–0.645、7.427–7.626 A。保留两期全部计数优于单阈值，但远不足以覆盖原生购买成本。
- 只针对 13v 完整策略开或关。若允许部署前直接重新观察，比较对象应改为对当前类型的取样，而非继续精细推断历史风险。

### 2026-12-14 — B39f.14g 切换后再付费（基线 901a52c）
- 提供最多四对新样本后，所测 n=0–3 的所有 j 均直接放弃，n=4–16 均先采样。n=9 时 j 从 0 到 16，立即启用的增益由 +15834.56 翻转为 −3352.92 A；允许重新采样后，两者预期最优增益分别为 +33617.31、+26974.14 A。均为旧历史已存在条件下相对退出的一万次模型值。
- 初始行动相同不代表后续行动相同。继续检验相同新收据能否因旧经历不同而改变停止时刻。

### 2026-12-14 — B39f.14h 相同新收据对照（基线 ff0a352）
- B39-14h.log，staleness_refresh 通过。n=9、j=0/8/16 的 16 种输入停止点与部署决策完全相同，价值分别 33617.31、30270.95、26974.14 A。每个可用节点 16 个价格组合在隔离 VM 中核对。
- 探索 n=0–16，比较 j=0 与 16，n=6、10、11、15、16 分别有 2、16、12、12、16 种输入的次数或输出不同。非随机抽取，下一轮优先复查 n=6 的脆弱边界。

### 2026-12-14 — B39f.14i 预算导致的差异（基线 9646890）
- staleness_link 通过，B39-14i.log 共 30 批原生。旧历史和六次一致在隔离 VM 中生成，最后一批旧历史及全部新采样原生核对。244 A 编译规则下 j=0 买三对后启用，j=1 买四对后退出。但实际每对 202 A，按实价重算 j=0 同样四对后退出。此结果不支持实价下的历史差异。
- n=15 在 190–244 A 离线检查中，j=0 与 j=3 的首对一致后行动持续不同；单独验证并检查完整策略。

### 2026-12-14 — B39f.14j 真实收费下的停止差异（基线 6eb2e78）
- B39-14j.log 五项通过，原生 78 批 1872 单费用复核一致。n=15 时，第一对新样本一致，j=0 停在第一对并启用，j=3 继续付费，之后三次不一致，结束时放弃。合并程序每对实付 204 A，两臂费用 204、816 A。旧历史为隔离执行，仅末批旧记录和新采样原生核对。
- 各 n 比较 17 个 j×16 种一致序列的停止次数与输出，实价重算 n=15 时 0 处改变，n=6 时 2 处改变。n=15 的历史经过探索选择，不估算总体收益。

### 2026-12-14 — B39f.14k 计入非典型路径（基线 0478bdc）
- 204 A/对参考价，近期 15 对全一致概率仅 0.11571%，再同时满足 j≤1 约 0.0001894%。近期所有情形加权后，不再购买为 1236.98 A，按近期证据复查为 4152.72 A，使用旧风险记录再增 3.28 A，直接知道 ε 再增 359.94 A（均相对只按近期复查计算额外价值）。
- n=6 时旧记录边际价值在舍入误差内为零。既有记录免费，若要追溯购买尚须扣除费用。

### 2026-12-14 — B39f.14l 旧记录的增益集中在哪里（基线 b200d2e）
- n=15 时，13 对一致占 3.158%，却贡献 3.27844 A，全一致仅贡献 0.000147 A。固定预先购买 0–16 对，以 204 A 计入购买费用后，16 对在所测范围中最高，忽略旧记录 1219.96 A，使用旧记录 1223.19 A。零预购、最多四对部署前取样时为零。
- 旧记录免费时才有以上提升，不能为此专门支付 61696 A。下一项优先检验按观测结果提前停止预购的价值。

### 2026-12-14 — B39f.14m 同预算分段停止（基线 f9375a2）
- 总额最多 16 对、每对参考 204 A。旧记录未知时最优固定为预购 12 对，预计 +527.51 A，动态 +1416.82 A，平均预购 6.62 对。旧记录可用时动态 +1416.88，准确知道 ε 时 +1821.78 A。
- 比较 14l 须注意总样本约束已改变。旧记录的边际价值约 0.06 A，表明有必要优先核对动态停止的真实费用。

### 2026-12-14 — B39f.14n 实价两阶段程序（基线 74679c6）
- B39-14-all.log 7 项通过，214 批 5136 单均与导出账本一致。价格迭代 204→236→235→235，每对 235 A，42 个继续节点按 16 种输入核验。原生三条轨迹分别为先 12 对后 3 对退出、先 2 对提前退出、先 12 对后 2 对启用。
- 万次部署模型中动态期望提升 1199.09 A，预购均值 6.17 对；按同样单价，最优固定预购 12 对预计提升 135.91 A。实际测量的是采样程序；风险均值 5%、机会数、时点和后续收益矩阵预设。

### 2026-12-14 — B39f.14o 停止路径全枚举（基线 c09b620）
- allocation_exposure 通过，B39-14o.log。1639 条终止路径，四型概率各为 1，5% 情形前向值与逆推一致，平均共买 6.69 对，启用率 6.87%。实际 ε=0、0.1 的预计增益分别 +2758.94、−360.76 A，线性混合临界约 8.84%。
- 以 235 A 同价按已知 10% 风险重新规划仍可得 +105.32 A，20% 时不再购买。模型风险错估确实影响决策。

### 2026-12-14 — B39f.14p 已付路径的复用价值（基线 d55b2d0）
- B39-14p.log，allocation_reuse 通过。81.2722% 未进入复查，后验仍为 5%。完整路径后验均值 4.865%–5.471%，平均仍为 5%。在下一轮部署模型中完整路径增益 0.01288 A，单记是否启用或复查次数均在舍入误差内为零，完美识别 ε 则 438.80 A。
- 免费历史复用不应自动按 14d 的专门采样收费，但任何大于单轮收益的额外读写都可能使其不值得。

### 2026-12-14 — B39f.14q 多轮累积的历史价值（基线 ffa4c06）
- B39-14q.log，allocation_histories 通过。64 轮后完整路径对下一轮增益约 2.50–3.12 A，启用位 0.67–1.02 A，单个高风险信号 0.80–1.10 A，复查次数 0.55–0.84 A。完整路径单轮区间含 14p 的独立值。
- 64 轮的完整价值上界只支持每轮约 0.049 A 的额外记录成本。按整 A 收费时须优先考察能否复用已有终态。

### 2026-12-14 — B39f.14r 复用返回字节（基线 ad43971）
- B39-14r.log，allocation_tags 通过。把 0/1 两个终态拆成 16 个符号，继续状态和 1639 条终止路径的动作不变。两种终态各一组原生新旧对照，共 4 批，末批增量均 94 A。只验证信号导出，不包含跨轮持久化和推断。
- 64 轮后相对无历史的增益界 1.51–2.02 A，高于单记是否启用的 0.67–1.02 A；完整记录 2.50–3.12 A。

### 2026-12-14 — B39f.15a 跨轮搬运成本（基线 492a995）
- 首次只写对照违反既有导入断言，15a2 移除该臂后残留变量导致编译失败。修正后 B39-15a3.log 两项通过，含 14r 回归共 13 批。1/16/64 字节写入分别 3/3/6 A，写入后取首字节并加本轮高价指示的完整增量 47/47/50 A，C/H 相同。
- 专门写入一次也超过 14r 的 64 轮终态复用价值上界。已有输入旁增加字节可能不再多收费，尚未计入读取更多字节、压缩或重新输出。

### 2026-12-14 — B39f.15b 无条件保留会亏（基线 412328a）
- B39-15b.log，retention_decay 通过。1024 等分近似，64 轮后 h=0 全保留胜清空 1.732 A；h=0.02 时全保留 −1.163 A，按风险淡化 +0.085 A；h=0.1 时全保留 −2.426 A，匹配衰减接近零。256 等分同方向，微小差异受舍入影响。
- h 是风险类型跨轮翻转概率，区别于单轮内市场切换率 ε。上述免费推断使用研究者给定 h。

### 2026-12-14 — B39f.15c 终态历史的识别极限（基线 b4b9a38）
- B39-15c.log，retention_identification 通过。h=0 对 0.5，64 轮正确率至多 50.0564%，1024 轮至多 50.9085%。h=0 对 0.02，64 轮至多 50.0323%。均为等先验二选一上界，不把准确率当作实测。
- 限于固定 14r 观测策略。风险模型难辨，仍能对候选模型加权，依据后验收益决定是否值得更改行动。

### 2026-12-14 — B39f.15d 四模型加权决策（基线 9702de1）
- B39-15d.log，retention_unknown 通过。似然单阈值中，14r 符号索引 3、4、2 的命中次数最佳。混合先验下 64 轮免费历史贡献 0.003712 A。h=0、0.02、0.1、0.5 的实际差为 +0.04358、+0.00339、−0.01414、−0.01798 A。
- 误当永久稳定的规则在 h=0.5 时损失 1.137 A。均按统一每对 235 A 计，未扣程序差异、推断与跨轮保存。

### 2026-12-14 — B39f.15e 程序成本改变读出判据（基线 c53cd84）
- B39-15e.log，retention_prices 通过，原生 6 批。65 个计数与冷启动在两风险下只有两组收益；41、42 节点分别实付 234、235 A/对。按原计数直接采用增益 0.01793 A；在这组候选中按实价选择，增益 0.41137 A。最优固定与基准均 1199.09 A。未计维护历史成本。
- 1 A 价差可改变决策边界。对照限定在这两套程序，不证明相对于其他固定程序仍有优势。

### 2026-12-14 — B39f.15f 仅凭最近信号切换（基线 644a41f）
- B39-15f.log，retention_window 通过。最近一个 14r 终态索引 3 或 4 时切到 41 节点程序，其他保留 42 节点程序。单次增益在四种 h 下为 +0.08819、+0.08075、+0.05097、−0.09790 A，等权 +0.03050 A。
- 计数在测试的 1–64 轮中 64 轮最佳，命中至少八次切换。但单字节另写 3 A 就超过 +0.41137 A，故优先检验直接后继选择。

### 2026-12-14 — B39f.15g 终态决定后继（基线 c408acf）
- B39-15g.log，retention_feedback 通过。12 批原生核对四条程序交接。旧和新终态仍为每批增量 94 或 93 A，后继首批 47 A。固定表预置的 240–243 同时表示本次决定与下一轮程序，宿主不再传入额外历史文件。
- 64 轮按真实符号分布闭环传播，四个 h 相对固定 42 节点策略分别 +5.740、+5.254、+3.315、−6.252 A。等权提升约 2.014 A，固定 41 节点 −92.268 A。没有为切换另收费用。

### 2026-12-14 — B39f.15h 保留选择的价值（基线 9513ae8）
- B39-15h.log 误将固定的 1639 条断言用于另一程序的 1389 条。保留原断言并增加对各程序独立前向路径数、四种潜在状态启用概率的检查，B39-15h2.log 通过。
- 81 套阈值中，42 节点仅索引 3 时切换，41 节点在 13 个符号上保持原选择。64 轮预计切换 2.588 次，四种 h 收益差 +50.956、+30.005、−3.008、−27.238 A。均值 +12.679 A，切换费 1 A 后 +10.090 A。每次切换成本到 4.898 A 则没有候选优于不切换。

### 2026-12-14 — B39f.15i 保留策略的风险边界（基线 39d1d56）
- B39-15-all.log，9 项通过，39 批 936 单核账。两种选择规则都完成四种交接，抽测交接没有额外写入。64 轮 h 在 0.0868 到 0.0869 之间变号。8、16、64、256 轮四环境等权平均增益分别 0.49、1.63、12.68、61.20 A。
- h=0.5 下 81 套阈值均不优于固定 42 节点程序。若要求最坏情形不亏，固定基准是该候选集的保守解。

### 2026-12-14 — B39f.15j 固定对照报价扫描（基线 8b9b2b5）
- B39-15j.log，retention_benchmark 通过，8 批。77 个报价生成三种不同可达树。43、42、41 节点实付 236、235、234 A/对，64 轮相对固定 42 节点分别 −762.62、0、−92.27 A。基准仍为所测最佳，报价不是个体可见的未来价格。
- 允许不同树相互切换时仍须检查额外的 43 节点选择。

### 2026-12-14 — B39f.15k 扩大候选集（基线 9877aed）
- 初次提取分布函数后遗留作用域外参数，B39-15k.log 编译失败；传入对应树独立前向报告后 B39-15k2.log 通过。三种树、任意两树组合、两个起点共 486 套。0 或 1 A 切换费下均值最佳仍为 15h 策略。
- 零费时均值最佳方案最大遗憾 27.238 A。确定性最小最大遗憾方案从 41 节点开始，进入 42 节点后不再切回，最大遗憾 23.470 A，平均仅 +1.849 A。均为四种指定风险下的模型值。

### 2026-12-14 — B39f.15l 先验偏移和突变（基线 9d31583）
- 离线传播，π=0.49、0.50、0.51 相对各自更强固定程序 −70.40、−3.01、−71.69 A，相对打乱使用顺序 +24.22、+24.23、+24.22 A。固定程序比较方已知长期占比，实验程序未获该信息。
- 风险各占一半，先 L 后 H 与反序净差 +641.61、−598.05 A。初始必从 42 节点开始，前后使用频率天然不均，需按时间匹配的无信息对照。

### 2026-12-14 — B39f.15m 消除初始动作偏差（基线 883c8d4）
- 先 L 后 H 与反序的 ±600 A 不能归因于学习。按初始时间趋势匹配后，32 轮块相对无信息链分别 +49.12、+48.91 A，两方向相对固定程序均值 +21.78 A。改用平稳起点，前两项仍为 +52.58、+52.33 A。
- 块长 1、4、8、16、32 的平均信息增益 −4.60、−2.90、+2.16、+18.03、+49.02 A，按同轮打乱差异小于 0.003 A。块长 8、16 有正信息价值但仍不敌固定程序。

### 2026-12-14 — B39f.15n 主动切换的识别极限（基线 b168122）
- 按 DEV-B39-RETENTION.md 15n 复跑，13 项定向测试通过，51 批 1224 笔逐笔核账符合。三个渠道各 3 对过程，64 轮精确递推。
- 15h 下稳定与逐轮独立重抽的等先验正确率上界分别为 50.0193%、50.0407%、50.0542%。即使保留终止边，稳定对 h=0.1 也至多 50.0491%，两种突变方向至多 52.7826%。策略依赖持续性假设，不能据收益推断个体识别了变化率。
- 局限于上述信号和策略。下一步量化延长观测期能否解除限制。

### 2026-12-14 — B39f.15o 识别所需时间（基线 b675541）
- cargo test --offline --locked -p ocee-world-kernel --lib retention_horizon -- --nocapture 通过。DEV-B39-RETENTION.md 15o 三渠道六时长，无随机样本。
- 完整终止边 4096 轮上界 53.4830%，65536 轮平衡二值计数达到 54.5942%，262144 轮达到 65.3417%。同时长仅程序号与双重决定的计数分别为 51.1173%、55.1584%。下界不能排除更高正确率。
- 只比较两个极端环境，需长期不变的生成规则和外部计数。下一步放宽平衡限制检验稀有符号。

### 2026-12-14 — B39f.15p 非平衡计数（基线 c37fcf4）
- cargo test --offline --locked -p ocee-world-kernel --lib retention_rare -- --nocapture 通过。按协议 15p 三渠道各筛 999 个参数，五时长精确算分。
- 双重决定和完整终止边均选 q=0.94（可等价计 6% 少数事件），达到 60% 分别需 35381、35343 轮，65536 轮达到 66.4828%、66.4962%。仅程序号选 0.311，262144 轮仍只到 52.4244%。
- 两个渠道在此计数器上很接近，不能推出信息等价。下一步用下一市场付费决策的期望增益评价这些历史。

### 2026-12-14 — B39f.15q 正确率与支付意愿（基线 4cb2aac）
- cargo test --offline --locked -p ocee-world-kernel --lib retention_transfer_value -- --nocapture 通过。按协议 15q，6 档期长、2 种变化率、2 种策略，计数概率精确枚举。
- 无信息时选择 15h 已比固定多 11.8591 A，完美信息最多另增 13.6191 A。35381 轮分类正确率达 60% 时，决策增益到小数八位仍为零。65536 轮增 0.9370 A，262144 轮增 8.8277 A。只扣一次写入各剩 −2.0630、+5.8277 A。
- 尚未支付每轮更新、读出等费用。下一步检验零增益是否由所有计数下决策一致导致，定位决策和支付门槛。

### 2026-12-14 — B39f.15r 决策门槛与单次写入（基线 063c85f）
- 按 DEV-B39-RETENTION.md 15n 命令，输出名改为 B39-15r-ok。初次指数溢出导致边界检查失败，改用对数求和，等待旧进程释放链接目标后复跑。16 项定向通过，51 批 1224 笔账目复核通过，长时推断为概率计算。
- 35381 轮最小似然比 0.618173，高于改选门槛 0.534539。46076→46077 轮从 0.534548 降到 0.534535，首次可改选，增益约 0.000000706 A。100166→100167 轮从 2.999982 到 3.000052 A，首次覆盖一次 3 A 写入。
- 条件为 15q 两种环境等概率、下一市场独立起步且仅共享变化率。即使仅每轮额外收 1 A，单个后续市场的完美信息价值也不足以补偿上述历史成本。下一步考察可直接复用的原生账本信号，避免每轮单独维护计数。

### 2026-12-14 — B39f.15s 采购记录的信息上限（基线 0d4b211）
- cargo test --offline --locked -p ocee-world-kernel --lib retention_receipt -- --nocapture 通过。DEV-B39-RETENTION.md 15s 枚举两程序 1639、1389 条采购路径，逐终止边核对概率。
- 双重决定、加采购笔数、完整奇偶路径的正确率上界在 64 轮为 50.0407%、50.0589%、50.0809%，4096 轮为 52.5930%、53.7791%、55.2148%。即便免费存取也达不到 60%。
- 限于 15h 采样与指定环境，不涵盖部署期实付。下一步求任意读出对新市场的价值上限。

### 2026-12-14 — B39f.15t 任意读出的增益上界（基线 01c21c3）
- 按 15s 命令复跑，2 项通过。15t 协议三个渠道、四个时长，以两种二阶矩实现交叉验证。
- 4096 轮双重决定、加采购笔数、完整路径的选择价值至多 0.14543、0.30485、0.56820 A。上界分别在 20270、13922、10106 轮才达到 3 A。这些是必要条件，未证明届时足够。
- 仅针对下一市场一次选择，历史免费、变化率共享。下一步检验启用后结算能否提供更强信号。

### 2026-12-14 — B39f.15u 部署期反馈（基线 2f2a88b）
- 按 15s 命令复跑，3 项通过。协议 15u 四种误判率、四个期长，50% 对照复现双重决定。
- 1024 轮零误判的支付上界也只有 1.5765 A。16384 轮共同计数器的价值在误判 0、10%、25%、50% 时分别为 7.1191、0.4254、约 0、约 0 A。后两者不是能力上界。
- 此处反馈是理想化的模拟标签。下一步用 13h 成对价格记录构造可观测替代，并对比专门取样与复用。

### 2026-12-14 — B39f.15v 可见价格替代反馈（基线 4a954ac）
- 15n 命令，日志和 CSV 为 B39-15v，20 项定向通过，59 批 1416 笔核账通过。两条原生路径共 8 批，相对 Calibrate 增量均为每对 196 A，超过下一市场完美信息 13.6191 A。
- 15v 协议中每次启用后假设已有 1、16、64、128、256 对可复用。16384 轮后共同计数器预期增益分别约 0、0、0.5533、4.9770、6.9967 A。后两档足以覆盖一次 3 A 写入。
- 仅验证单对奇偶提取，跨对统计与长历史为离线积分，现有部署不保证产生足量独立对。下一步只在改选值得付费时写入。

### 2026-12-14 — B39f.15w 有条件发送（基线 fcb4b1b）
- 15n 命令输出 B39-15w，21 项定向通过，59 批 1416 笔核账通过。15w 四种历史、三档费用，零费用与原增益相符。
- 3 A 写入时无额外反馈的 65536 轮净增 0.17958 A。16384 轮每次启用后有 64、128、256 对时，发送率 2.05%、37.30%、42.50%，净增 0.00059、3.74869、5.70759 A。47 A 时均不发送。
- 假设默认可免费执行和历史已存在。下一步比较同一笔 47 A 的单次支付与逐市场支付。

### 2026-12-14 — B39f.15x 摊销与过期（基线 8cfce4f）
- cargo test --offline --locked -p ocee-world-kernel --lib retention_receipt_optional -- --nocapture 通过。协议 15x 四组证据、三种重抽率、32 个期限，两种收费。
- 逐市场 47 A 均不发送。一次 47 A、10% 重抽时，128 对从 4 个市场开始有利，最佳固定 8 个，净增 3.3882 A。256 对从 3 个开始，最佳 10 个，净增 11.7003 A。50% 重抽均无利。零重抽时最优落在上边界，未求无界最优。
- 期限由宿主按已知重抽率选定。下一步按观测强度逐条决定期限，检查错误的重抽率假设是否引起亏损。

### 2026-12-14 — B39f.15y 根据证据决定期限（基线 aa35336）
- 15n 命令输出 B39-15y，21 项定向通过，59 批 1416 笔核账通过。协议 15y 两组记录、三种主观模型、两种真实重抽概率。
- 正确假定 10% 时，128、256 对的发送后平均期限 8.61、9.53 个市场，净增 3.4415、11.8116 A，只略高于固定期限的 3.3882、11.7003。若实际 50%，同样决策净亏 21.3910、30.6206 A。两种重抽概率等权或只信 50% 时均不发送。
- 先验和策略仍为外部给定。下一步估算学习跨市场重抽率本身的价值。

### 2026-12-14 — B39f.15z 从市场判断分歧校准期限（基线 214125d）
- 15x 命令输出 B39-15z，定向 1 项通过。15z 两组记录各四个训练规模，二项积分，未使用真实类别作训练输入。无训练复现 15y 等权，均值单调且低于知情上限。
- 128 对组用 64 个历史市场对后净增 0.0892 A，完美知道重抽率也只值 1.7208 A。256 对组用 0、4、16、64 个历史市场对分别净增 0、0.1190、0.6378、2.1511 A，完美知情为 5.9058 A。64 对训练在实际重抽 10%、50% 时各为 +6.9261、−2.6240 A。
- 均已计一次有条件发送的 47 A，尚不足再付 3 A 独立写入。训练历史免费且各对独立，学习规则为宿主计算。下一步比较连续市场与独立训练对，量化相关性造成的错误确信。

### 2026-12-14 — B39f.16a 相邻分歧的相关性（基线 3818156）
- 复跑 DEV-B39-RETENTION.md 16a，1 项通过。两档记录、四档长度，递推全部计数概率，完美分类对照与独立翻转吻合。
- 256 对组 16 次比较时，独立近似与精确计数的高置信覆盖率分别 0.3995%、1.0467%，条件错误率 23.966%、3.877%。64 次时覆盖率 25.0033%、13.0356%，错误率 8.9756%、5.4625%。高置信覆盖变化方向依长度而异。
- 校正后 Brier 分数均不升。没有使用原生计费。下一步比较相同连续历史上的策略净收益。

### 2026-12-14 — B39f.16b 校准的决策价值（基线 3c79e2e）
- 按 16a 复跑，2 项通过。协议 16b 六组规模、三种训练与评价组合，独立对重现 15z 的两个 64 对结果，已扣条件发送 47 A。
- 256 对组 64 次相邻比较，精确计数与独立近似的净增益 1.91149、1.88122 A，发送率 9.41%、10.47%，平均期限 7.98、8.20 个市场。重抽 50% 下净亏从 2.9710 降到 2.3347 A。128 对组均值从 0.11075 到 0.11898 A。
- 校正的收益不足再付 3 A。下一步检验额外保留稳定票数。

### 2026-12-14 — B39f.16c 双计数（基线 999b895）
- 按 16a 复跑，3 项通过。16c 六组联合分布边缘均与 16a 一致。64 次相邻比较有 2114 个可达终态。
- 256 对组 64 次仅分歧、仅票数、联合净增 1.9115、1.6401、2.4952 A。16 次则为 0.6953、1.4588、1.5354 A。128 对组 64 次联合仅 0.3125 A。均未过 3 A。
- 同样的票数和变化次数可以来自不同顺序。下一步检验有限记忆保留顺序的价值。

### 2026-12-14 — B39f.16d 顺序记忆（基线 c171db7）
- 按 16a 复跑，4 项通过。协议 16d 两组各五档格数、65 个市场，五市场精确穷举上界检查通过。
- 256 对组每维 4、6、8、16 档的峰值状态数 38、87、164、585，增益 2.5478、3.2038、3.5334、3.8853 A。128 对组 16 档仅 0.6245 A。状态数少于双计数时也能获得更高价值。
- 需要随轮次改变转移表，峰值不含程序和计算费用。下一步将更新压成单张固定表。

### 2026-12-14 — B39f.16e 单张转移表（基线 2ad3af5）
- 按 16a 复跑，5 项通过。16e 两档记录各 24 种候选，按模型内 Brier 选择。两者均选 16×7×1 的初始中点方案，226 字节。
- 128、256 对组分别用到 96、84 个终态，净增 0.21345、2.09165 A。256 对组实际重抽率 50% 时亏 3.7049 A。固定表不能复现时变表的收益，未过一次 3 A。
- 测量候选范围有限。下一步按原生二值输入校验每个转移并测量收费。

### 2026-12-14 — B39f.16f 原生状态更新（基线 ba38478）
- 16a 命令输出 B39-16f，6 项通过。按 15i 审计改用 12 批 288 单，账目符合。隔离核验 226 条转移，原生 4 组状态依次 0→116→94→74→66，交易路径和每笔费用与基线一致。
- 取两字节并返回索引需额外 47 A，含查表 97 A，纯查表差额 50 A。已超过 16e 单次目标收益。外部提供分类票，原生只验证状态更新。
- 下一步尝试一次传入已有票串，避免重复启动和加载表，并核算摊销条件。

### 2026-12-14 — B39f.16g 票串批量处理（基线 3d311ee）
- 16a 命令输出 B39-16g，7 项通过，合计 22 批 528 笔核账通过，其中 10 批为本轮。原生交替和分块序列在 1、8、32、65 票上均与组合转移一致。
- 额外费用依次为 94、182、484、903 A。65 票相对逐票 6305 A 降低 85.68%，按 16e 的 2.09165 A 增益需至少 432 个目标共享重抽率且不另计分发。短串打印的 targets 沿用 65 票价值，仅为成本换算。
- 下一步按每种实际期长重算收益和摊销。

### 2026-12-14 — B39f.16h 按复用规模选长度（基线 1ec6a04）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_scale -- --nocapture 通过。按协议 16h 5 种读取量、6 种复用规模。
- 8、32、65 票单目标价值 0.71424、1.55695、2.09164 A，分别需 255、311、432 个目标。256 个目标最佳 8 票，均值仅 +0.846 A，两种重抽率条件下分别 +746.54、−744.85 A。432、512 个目标选 32 票，1024 个选 65 票。
- 平均盈利不能保证跨环境稳健。下一步先读 8 票，按实际前缀决定是否花钱继续。

### 2026-12-14 — B39f.16i 前缀决定续读（基线 b649eb5）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_continue -- --nocapture 通过。16i 原生 4 批 96 笔核账符合，续读增量 390 A，分支边缘还原直接读 32 票。
- 256 个目标时有 21.87% 概率续读，停读、全部续读、条件续读净收益各为 0.846、−130.242、8.731 A。432 个目标选择性续读为 243.423 A，高于直接 32 票 188.604 A。128 和 192 个目标不读。
- 保留前缀和选择规则由宿主实现。下一步冻结 256 目标规则并验证原生表可直接返回续读信号。

### 2026-12-14 — B39f.16j 原生续读决定（基线 0b38687）
- 16i 命令输出 B39-16j 通过，合计 12 批 288 笔核账通过，新增 8 批。按协议 16j 校验全部 226 条转移及 256 条前缀，23 条返回至少 208，表示续读；均匀枚举占比不代表模型概率。
- 原生 8 票仍为 182 A，续读仍为 390 A。256 个目标下，丢弃前缀并按续读子群终态校准损失 3.4254 A，平均剩 5.3054 A。
- 由宿主冻结表、输入分类结果、按返回码执行路由及期限估价。下一步分解不同重抽率下的真实风险。

### 2026-12-14 — B39f.16k 环境占比敏感性（基线 8793f38）
- 按 15n 命令输出 B39-16k，30 项定向通过；15i 审计改为 93 批 2232 笔，账目相符。16k 两种真实条件、五档环境占比，等权还原 16j。
- 低、高重抽率下续读概率 26.50%、17.24%，条件净收益 +858.1073、−847.4966 A。低重抽率占比需超过 49.689% 才盈利；49%、50%、51% 各为 −11.7507、+5.3054、+22.3614 A。
- 结论只适用于冻结策略，均值对先验敏感。下一步检验重新估价后是否应拒绝首次读取。

### 2026-12-14 — B39f.16l 首次付费与不读基线（基线 67bd1da）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_reprice -- --nocapture 通过。16l 共 11 档先验，已知重抽率时分段读取只损失首付，等权复现 16i。
- 256 个目标，保留前缀时低重抽率先验为 49%、50%、55%、75%、90% 的分段读取相对不读分别为 −6.8944、+8.7308、+110.4579、+70.1954、−153.9149 A。90% 时不读已值 2008.7563 A。只有中间一部分先验值得买。
- 分支和期限重新优化在宿主端完成。下一步扫描先验，检查读取区间是否断裂和对固定长度的优势。

### 2026-12-14 — B39f.16m 先验与购买区间（基线 b1024f8）
- 按 15n 命令输出 B39-16m，31 项定向通过，15i 核账改为 93 批 2232 笔，全部符合。按 16m 协议统计 GRID 的 101 个百分点。
- 分段读相对不读在 50%–78% 的 29 个网格点净增为正，均优于固定长度，后者仅 50%–76% 为正。分段读最高在 63% 增 172.9034 A，固定最佳增 149.2648 A。两者差距最大在 76%，为 43.6643 A。
- 仅为 256 个目标、保留前缀且免费重算策略的模型结果。不能推出区间外任意实数点、其他规模或未知先验时仍适用。后续可从先验本身的估计误差检验是否值得保留安全余量。

### 2026-12-14 — B39f.17a 错估先验的代价（基线 ee4ddc7）
- 按 DEV-B39-RETENTION.md 17a 复跑通过。101 行 GRID 与 16m 逐字一致。101×101 对照中每个本点规则均在同一读或不读类别内最优。
- ±1、5、10、20 个百分点下，原 29 个付费点仍严格胜过同估计不读的分别有 27、19、16、10 个。±5 时为 56%–74%，原 29 点最差相对不读 −77.8545 A，最大遗憾 81.1367 A。
- 此下界不保障绝对收益，亦未给定误差来源。下一步用过去判断估计先验，比较固定余量与后验。

### 2026-12-14 — B39f.17b 用历史支持数估计占比（基线 4a0f7d6）
- 17a 命令通过，协议 17b 五档规模。8 票状态支持低重抽的条件概率为 0.61419 和 0.34195，二项枚举的联合质量为 1。
- 无历史平均遗憾 547.80 A。8 条时频率反解 851.63 A，后验 417.05 A。128 条时直接、固定保护、后验分别 119.85、128.66、108.30 A，误付联合概率 5.80%、1.40%、8.45%。
- 匹配的均匀先验下后验平均表现好，但未控制误付率，且估计方式与购买门槛同时改变。下一步固定估计器分离安全余量。

### 2026-12-14 — B39f.17c 误付保护的代价（基线 57c470e）
- 17a 命令通过，同一后验下五档样本量四种付费门槛，按协议 17c 区分没有购买与零误付。
- 128 条时，无保护、固定 ±5 点、逐计数误付上限 10%、5% 的购买率分别 32.87%、19.30%、11.17%、8.40%。买入条件误付率 25.70%、12.05%、2.87%、1.15%，平均遗憾 108.30、115.33、125.15、129.83 A。
- 逐计数保护在汇总时偏保守。下一步比较汇总误付约束，另检验环境分布偏移。

### 2026-12-14 — B39f.17d 共享保护额度（基线 aaa84f7）
- 17a 命令通过，协议 17d 五种规模、两种接收方式、三个分布。128 条时逐计数限制相对同估计永不买增 18.72 A，按排序接收整个计数增 26.00 A，允许边界随机化增 26.48 A。
- 随机边界在均匀分布购买率 17.14%、条件误付率 10%，偏向大 p 时误付率升至 13.22%；8 条时偏向小 p 达 18.55%。共享保护不保证每次都安全。下一步同时约束两种偏移。

### 2026-12-14 — B39f.17e 双侧约束（基线 5c51869）
- 17a 命令通过，17e 五档规模。0、8 条拒绝，32 条仅接受 17，128 条接受 64–68，512 条接受 249–280。后两者在两端偏移的误付率分别为 3.29%/8.77%、9.87%/9.67%，均匀增益 22.76、30.89 A。
- 128、512 条在最差单一 p 仍有 −1.06、−6.99 A 的差额。相对同规则不读的增益未包含校准价值，不能直接用它判断读取档案的经济性。下一步与完全不读档案的规则对照并核算原生成本。

### 2026-12-14 — B39f.17f 档案计数的实价（基线 076eb2f）
- 17a 命令改用 -- sequence_reprice sequence_archive --nocapture --test-threads=1，2 项通过。隔离 324 次，原生 14 批 336 笔。首条 LEDGER 与测试名同一行，初审仅取 13 条；15i 解析前用 ^test \S+ \.\.\. (?=LEDGER ) 剥去测试名前缀后全部核账符合。
- 32、128 条相对无档案等权最优增 245.6592、426.6984 A，VM 分别收费 354、1275 A，净差 −108.3408、−848.3016 A。0 条的 −8.73076 是强制执行保护与无约束基线的差。
- 单字节表示一个支持位太贵。下一步每字节存八票，保留规则重新实测。

### 2026-12-14 — B39f.17g 位压缩档案（基线 567aa1c）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_archive -- --nocapture --test-threads=1 通过。原生 28 批 672 单按 17f 核账通过，隔离含两档所有 256 种单字节值、每种支持数的两种字节序。输入逆序以字节为单位。
- 压缩后 32、128 条实付分别 158、326 A，扣除费用增益 87.6592、100.6984 A，余量需覆盖生成和维护档案等未计成本，分别约每条 2.739、0.787 A。原生不负责取得支持位或选择期限。
- 下一步按前 32 条的信息决定是否续读至 128 条。

### 2026-12-14 — B39f.17h 选择性读取（基线 a561ca9）
- 17a 命令通过。按 17h 卷积 101 个占比、33 个前缀支持数和 97 个后段支持数，复现 17f 两种固定读收益。
- 首付 158 A，续费 168 A 时支持数 15–20 续读，续读率 48.98%，净增 150.6672 A；续费 326 A 时仅 16、18 续读，续读率 17.88%，净增 95.8008 A。双侧偏移误付率分别为 3.31%/9.09%、0.97%/2.81%。
- 后者低于直接长读。前者的差价需单程序原生验证。

### 2026-12-14 — B39f.17i 单程序早停负结果（基线 ac0244f）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_adaptive -- --nocapture 通过，协议 17i 隔离 3201 组，原生 12 批 288 单核账相符。
- 早停 319 A，读完 377 A。按 17h 原规则重算 150.6672−(319−158)+(168−58)×0.489762=43.5410 A，低于直接整读 100.6984 A。首次安装与输入不能按短程序计费。
- 下一步用独立后段程序，只传入前缀计数和余下 96 条。

### 2026-12-14 — B39f.17j 独立后段程序（基线 33acd51）
- cargo test --offline --locked -p ocee-world-kernel --lib sequence_split -- --nocapture 通过，17j 隔离覆盖 3201 组，原生 24 批 576 单按 17f 核账。第一段返回支持数与动作，后段使用实收计数。
- 首段 158 A、续读 279 A。冻结支持数 16 或 18 时续读，按 17h 计算 95.800844+(326−279)×0.178847 ≈104.2067 A，比直接整读多 3.5083 A。忽略额外分发费用。
- 下一步检查环境偏移、路由附加费与用实际费用重新定价。

### 2026-12-14 — B39f.17k 收费与分布偏移（基线 3bcb2e1）
- 按 15n 命令输出 B39-17k，34 项定向全部通过，17f 审计 157 批 3768 笔相符。17k 均匀权重下短、长、单程序、冻结两段和实价两段分别净增 87.6592、100.6984、43.5410、104.2067、106.0728 A。
- 冻结两段每次续读另收费超过 19.6162 A 即不如长读。长读在两种偏移下为 31.8790、169.5177 A。实价续读增加前缀 19，偏移收益 94.7677、117.3778 A，买入条件误付率 1.19%、3.52%，并非对每个分布都优于长读。
- 两段均由宿主路由。下一步复核新增决定的原生费用。

### 2026-12-14 — B39f.17l 重新定价后的原生决定（基线 3859814）
- cargo test --offline --locked -p ocee-world-kernel --lib -- sequence_split sequence_reprice --nocapture --test-threads=1 通过 2 项。17l 两套各 3201 种前后计数，原生 42 批 1008 单按 17f 核账通过，费用 158/279 A。模型选择索引与新增 VM 表一致。
- 16、18、19 续读，17 直接买，其余不买；长读后 64–68 买。均匀模型续读约 24.69%，净增 106.0728 A，相对整读多 5.3744 A。冻结规则的路由附加费临界值为每次续读 21.7679 A。
- 规则是外部按已知模型生成，支持位免费预存，路由及期限选择未全部原生化。下一步考察历史产生时是否能以足够低的边际费用维护支持位。

### 2026-12-14 — B39f.18a 判断位复用（基线 d4d6a39）
- 按 DEV-B39-ARCHIVING.md 18a 复跑，1 项通过。两张表各隔离 256 条输入，原生 6 批 144 单账本相符。编码 194 及以上表示支持低重抽，边缘支持率与 17b 一致。
- 每组原表与重编码表相对 Calibrate 均多 182 A，编码增量 0 A。若只为校准新增计算，32 条需 5824 A，已超过 17f 的 245.66 A。
- 未持久化判断。下一步测量保留原始状态同时更新支持计数的费用。

### 2026-12-14 — B39f.18b 单条维护费用（基线 36706f9）
- 按 18a 命令过滤 archive_counter 通过。1024 次隔离检查，12 批 288 笔核账。原生计数依次 0、1、2、2。
- 保留状态同时带入并返回累计计数，182→204 A，每条增量 22 A。仅 32 条就需 704 A，超过整组决策价值 245.66 A。未含末次查询费。
- 下一步用同一次 VM 执行中的批量维护拆分更新与移交费用。

### 2026-12-14 — B39f.18c 批量更新（基线 e1b9291）
- 18a 命令过滤 archive_group 通过，9 批 216 笔核账，完整返回的所有状态一致。4、8、16、32 条附加计数实付 33、41、58、91 A。
- 32 条逐轮需 704 A，当批追加只需 91 A。相对不做 8 票判定的 Calibrate 则多付 1466 A，超过 245.66 A。仅在已有状态计算上附加才可能盈利。
- 未在程序中执行购买。下一步将计数与决定一起返回。

### 2026-12-14 — B39f.18d 首段计数与动作（基线 ba47f1f）
- 18a 命令过滤 archive_decide 通过，隔离 66 组，原生 15 批 360 笔核账通过。15–20 分别返回 0、2、1、2、2、0，短表在 16 返回 0。
- 每组相对 Calibrate 原程序 1375 A，追加计数与动作后 1489 A，增量 114 A，少于 17g 的 158 A。32 条短规则扣增量剩 131.6592 A。尚未计目标期限选择等开销。
- 下一步跨批续传真实计数，测算后段执行费用。

### 2026-12-14 — B39f.18e 跨批传递（基线 1fb6ec9）
- 18a 过滤 archive_carry 通过，隔离 3201 组，原生 18 批 432 笔核账。两条轨迹计数 16、31、47、63 与 19、35、51、68，最终分别拒绝与购买。
- 后三批重复使用日常判定时增量 96、96、137 A，共 329 A。高于已有压缩票串的续费 279 A。前者不需要另存全部支持位。
- 宿主搬运前批计数，不预知后续票。下一步允许中途退出，核算每个新增决定的成本。

### 2026-12-14 — B39f.18f 每批重估（基线 0c0e597）
- 按 18f 过滤 sequence_reprice 通过。101 档占比，四个阶段、五个对照。64/96 条停止时的购买计数区间分别 33–34、48–51。
- 固定短读、冻结 17l、按 329 A 重新决定是否一次读完，净增 131.6592、137.7280、139.2643 A。逐批重估按免费中途决策和 137 A 后段预算分别增 180.0699、155.7688 A。两者都不进入第四批。后者平均 1.43266 批，误付 0.44%/0.69%。
- 下一步测量 64、96 条实际决策费用，并复核真实跨批动作。

### 2026-12-14 — B39f.18g 原生三阶段动作（基线 82ad540）
- 18a 过滤 archive_stages_native 通过，隔离覆盖 3267 种组合，原生 22 批 528 笔核账通过。四条实际分支分别终止在 48 买、52 拒、33 买、36 拒，宿主根据动作码转入后段。
- 三段增量 114、125、131 A。后两段低于 137 A 预留。下一步依据实测增量重算并检查日常任务无法完全承担原程序时的盈亏。

### 2026-12-14 — B39f.18h 成本分担边界（基线 76497e8）
- 按 18f 命令通过，协议 18h 七档成本和 25 次二分。分担 0% 时最优首段续读 15、16、18、19、20，第二段 31、32、35，第三段终止。净增 160.7330 A，原冻结规则 160.4378 A，平均 1.4923 批，偏移误付率 0.45%/0.72%。
- 分担 5%、8%、9% 时最优各增 71.5543、22.5311、7.9092 A，9% 时不再续读。额外每批 131.6591 A（原 1375 A 的 9.5752%）即打平。完全为学习新算应退出。
- 该边界依赖输入格式。下一步打包原始 8 票并同时优化日常基线。

### 2026-12-14 — B39f.18i 八票直接映射（基线 99a4985）
- 18a 过滤 archive_packed 通过。每臂隔离核对 33 种支持数和 8 组覆盖所有票串的混合输入，11 批 264 笔原生核账通过。
- 32 条已有八票字节时，全部状态 407 A，全部状态加动作 520 A，增量 113 A。只计算计数与决定 366 A，仍高于 245.6592 A。输入是已有八票的编码，非已经统计好的支持位。
- 下一步核实压缩格式的全序列跨批收费及临界复用规模。

### 2026-12-14 — B39f.18j 压缩跨批实价（基线 fbd3c68）
- 18a 过滤 archive_packed_chain。首次编译遗漏旧格式下计数位置参数，补回旧格式 257、压缩格式 33。B39-18j-check 通过，23 批 552 笔核账相符。实际三条路径均购买。第四段仅测价。
- 日常计算每批 407 A，附加决策四段增量 113、123、129、135 A，独立计数及决策 366、376、382、388 A。状态、计数、动作与各阶段规则一致。
- 下一步将每个目标单独计价的支出和可复用的档案成本分开求临界规模。

### 2026-12-14 — B39f.18k 复用规模（基线 6aa9efd）
- 18a 过滤 sequence_reprice 通过。逐一算 1–8 组，每组 256 个目标。按实价附加学习一组净增 162.7176 A，平均 1.4923 批，续读动作与 18j 一致。独立计算一组 −120.3408 A，应拒绝；两组 +144.9668 A，平均 1.1961 批。两组独立计算只在 16、18 时进入第二批，仅 32 时进入第三批。
- 相同占比 p 下独立目标组共用一次估计，未计采集、等待、额外分发费用。下一步检验档案在复用前已失效的风险。

### 2026-12-14 — B39f.18l 档案过期压力（基线 22ad1f3）
- 18a 过滤 sequence_reprice 通过。18l 冻结两种最小回本情形，目标占比独立重抽时相对无档案分别为 −482.9569、−1023.6162 A。
- 附加一组、独立两组分别在失效概率 25.20%、12.41% 附近打平。25% 时前者仍有 1.2990 A，后者亏 147.1789 A。临界值针对冻结规则。
- 下一步让已知失效风险参与估计、门槛和续读。

### 2026-12-14 — B39f.18m 已知过期概率（基线 edf9e20）
- 18a 过滤 sequence_reprice 通过。18m-check 在零购买时输出 None。两个场景各九档，零失效复现 18k，完全失效时均应拒绝。偏移评价在原档案 p 上加权，失效后目标另按均匀分布生成。
- 独立两组 15% 时从 −30.3206 变为 +10.6994 A，20% 应拒绝。附加一组 30% 仍增 20.1078 A。5% 反例为两组从 +86.5377 下降到 +69.0551 A；不能认为换表总是更好。
- 下一步分离门槛和估值的变化，比较沿用旧表。

### 2026-12-14 — B39f.18n 失效反例归因（基线 44f31dc）
- 18a 过滤 sequence_reprice 通过，协议 18n 两种场景四组消融。5% 失效时独立两组，仅重定续读仍为 86.5377 A；只更新估值 87.8727 A，但一侧条件误付率 13.83%，超过 10%。只换门槛 67.6222 A，两者均换 69.0551 A。
- 新门槛移除 32 条时唯一的购买点 17，独立两组平均批数 1.1961→1.2704。附加组只换估值也有一端误付率 11.47%。下一步在不削弱不买方案的前提下，搜索风险合格的替代购买方案。

### 2026-12-14 — B39f.18o 局部替代（基线 8c07c96）
- 按 18a 过滤 sequence_reprice 通过，18o 保持不买方案不变，失效率 5% 下 17 票时 101 个购买候选中选出按 59% 先验生成的方案。该点在 101 个目标占比上相对固定不买方案均无负差。
- 附加一组从 128.2418 增到 130.3246 A，仍略低于冻结的 130.4339 A；独立两组从 69.0551 增到 86.8346 A，略超 86.5377 A。全路径条件误付前者 0.41%/0.91%，后者两端均为 0。不是逐笔盈利保证。
- 下一步检验能否把候选替代推广至所有阶段和计数，避免挑选单个有利反例。

### 2026-12-14 — B39f.18p 逐计数约束购买风险（基线 7c91c99）
- 按 DEV-B39-ARCHIVING.md 复跑，42 项定向检查通过，400 项过滤。独立核对 291 批 6984 笔扣账，长度与总额一致。SAFE18 对应失效率 0/5/10/15/20/25/30/50/100%，下列为事前退出前的模型期望 A。
- 共用日常计算一组相对 18m 增量 7.92/12.85/8.22/10.51/26.23/23.74/20.09/9.87/0，专用两组 31.73/55.33/24.48/26.37/64.37/63.76/50.32/27.98/0。两端全路径购买条件误付均 ≤10%。专用 5% 得 124.38，高于局部修复 86.83；20% 仅余 4.27，25% 已为 −33.87，应退出。共用在 30% 得 40.20，50% 退出。
- 同时改变候选与购买门限，不能把收益归于风险限制本身。原生只计代表路径费用，外部分类、打包、生成策略和等待未计。下一轮取消已知失效率，先隔离参与决策。

### 2026-12-14 — B39f.18q 无失效标签的参与决策（基线 a5dda3f）
- 按 DEV-B39-ARCHIVING.md 运行 sequence_reprice，命中 1 项通过。0/30% 失效两类的历史大差距概率仅 5.6465%/8.8308%，固定策略参与分别得 177.35/−103.21 A。无历史 37.07 A，一对未改变决定，32 对 43.93，128 对 57.47，仍低于已知类型的 88.68。
- 128 对后两类参与率 89.09%/41.72%。未观察真实失效事件，依赖给定似然、历史完整且免费、类型持久。结果只衡量进入收益，不保证每类误付。接下来检验逐次查阅是否值得。

### 2026-12-14 — B39f.18r 付费查阅历史（基线 04b0539）
- sequence_reprice 1 项通过。免费动态同 18q 的 57.47 A。每对 0.1/0.2/0.25 A 时最优固定长度 118/34/0，净 44.71/37.58/37.07；动态平均读 77.28/47.58/34.01 对，净 48.21/41.98/39.95 A。
- 0.5/1/113 A 均不读，直接参与。当前阈值 8 为预设，查阅费为假设，未实测。下一轮扫描二值信号阈值。

### 2026-12-14 — B39f.18s 信号阈值敏感性（基线 5f62f74）
- sequence_reprice 1 项通过，224 个组合，阈值 8 七行去除新增字段后与 18r 完全一致。0/0.1/0.2/0.25 A 的动态最佳阈值均为 8，收益与阅读量见 18r。0.5/1/113 A 所有阈值均不读。
- 0.25 A 下阈值 5 至 12 才值得动态读，7/8/9 分别净得 39.55/39.95/39.72 A。允许固定长度也选阈值后，最佳为差 ≥11、读 7 对得 37.40，比不读好。动态相对该对照优势降至 2.55 A。
- 仅覆盖二值绝对差、同一持久类型与给定似然。未验证个体自行习得信号分布和原生读取价格。下一步应测量已存历史按次访问的真实边际成本，检查跨任务摊销。

### 2026-12-14 — B39f.19a 成对记录的原生增量（基线 199b0bd）
- 按 DEV-B39-ARCHIVING.md 跑 history_meter，1 项通过。1089 种输入对、17 批 408 笔原生交易，快照重放与独立扣账核对通过。
- 固定导入 256 字节、循环 0 次相对 Calibrate 多 142 A（安装和输入 119、尾段 23），每多处理一对尾段恰增 10 A，含读取、比较、计数和循环。128 对程序安装再多 1 A，总计 1423 A。仅传所需前缀 1/2/4/8/16/32/64/128 对分别 134/144/164/204/285/447/772/1423 A。
- 一次任务的信息收益上限 51.60 A 已低于此实现首次读一对。宿主提供原始计数对，不含采集和停止决策费用。下一步用实价重算共享同类任务的门槛。

### 2026-12-14 — B39f.19b 同类任务共用历史（基线 32a0001）
- sequence_reprice 1 项通过，18s 的 224 条 PAID18 逐行一致。19a 八档固定前缀中首个正增益出现在 63 个任务，读 64 对后每任务多 0.16151 A。动态估算第 43 个任务转正（+0.18315，平均读 38.74 对）。
- 128 个任务分别增 9.28/11.77 A，256 个增 14.84/15.82 A。相对 37.07 A 不读基线；未扣停止、选择及转发开销。动态方案尚无原生停止实现。下一轮测量导出与再导入选择的真实扣款。

### 2026-12-14 — B39f.19c 计入选择与复用（基线 97cc9bc）
- history_cache 与 sequence_reprice 共 2 项通过。17 批 408 笔核账、重放一致。64/128 对首次含选择为 792/1454 A。单独导入 52 A，随另一字节附带增加 13 A，两侧边界费用相同。
- 首次费用加后续每任务传递费，独立转发两档均不能回本，附带 64 对也无法回本。128 对每任务毛增 20.39677 A，严格超过 1454+13×(任务数−1) 需 195 个同类任务。19b 的 63 仅为免转发、未计选择的估计。
- 附带对照假设原有字节本就需要传递，宿主负责接线。下一轮用同一字节的空闲位传递并验证原状态更新。

### 2026-12-14 — B39f.19d 共用状态位（基线 bb0ffcd）
- history_packed 1 项通过，11 批 264 笔核账与重放一致。原状态 52 A、联合状态 53 A，增量为 1 A。两条输出链 1→3→1 与 0→2→0，决策保留且日常状态照常翻转。
- 若后续任务本来就要维持这一字节且初始日常状态为零，128 对需 75 个同类任务，64 对套用同样转发费需 70 个。未包含从状态取出决策后实际分派任务的费用。下一步检验失效率类型本身会变化时复用过期的影响。

### 2026-12-14 — B39f.19e 限制过期经验（基线 702d63d）
- 初次编译误把模型调用插入原生对照，已移除重复调用。sequence_reprice 重跑 1 项通过（19e2）。无类型重抽时 64/128 对在第 70/75 个任务回本。每步 0.25% 重抽时为 89/92。
- 0.5% 下 64 对不能回本，128 对在 161 回本，175 停用累计 +8.16 A，用满 256 则 −189.52 A；1% 及以上两者均不能回本。相对始终参与，含 1 A 传递，期限通过外部日程实施，8.16 A 未必足以支付计时。下一轮检验固定用满 256 但事先调整决策表能否避免计时。

### 2026-12-14 — B39f.19f 全期决策表（基线 05abe5d）
- history:: 和 sequence_reprice 共 4 项通过，55 批 1320 笔原生交易核账与重放一致。0.5% 重抽，固定 256 任务，64 对调到 ≤6 后仍 −260.20 A；128 对改为 ≤11 后由 −189.52 改为 −109.74 A。原生复核新表两侧，首次仍 1454 A，转发增量仍 1 A。两者均应不学。
- 极小尾部概率下等价到浮点精度的亏损门槛无解释意义。下一步尝试在首次读取中摊薄循环控制费用，检验能否节约至少 110 A。

### 2026-12-14 — B39f.19g 单次读取的循环开销（基线 2171090）
- history_unroll 1 项通过，516 个隔离输入，9 批 216 笔核账及重放一致。1/2/4/8 对每轮的安装输入增量 140/156/188/252 A，尾段 1314/1186/1122/1090 A，合计 1454/1342/1310/1342 A。决策两侧一致。
- 四对一轮在这四档节约最多（144 A），19f 的 128 对、≤11、0.5%、256 任务模型由 −109.74 转为 +34.26 A，每任务仅余 0.134 A。对未计分派费用非常敏感。下一步测量不同前缀并求联合门槛及可承受的重抽率。

### 2026-12-14 — B39f.19h 读取长度与成本（基线 e9d1ffe）
- history_unroll 1 项通过，1296 个隔离输入，33 批 792 笔扣款与重放一致。32/64/96/128 对最低增量 445/744/1027/1310 A，对应每轮 2、2 或 4、4、4 对。临界点两侧同价。
- 32 对按每轮 8 对展开反而多付 72 A。四档均按已有原始计数对定价。下一步计入转发，联合选择长度、门槛和使用期限。

### 2026-12-14 — B39f.19i 联合回本门槛（基线 4557cd9）
- 按 DEV-B39-ARCHIVING.md 复跑，5 项通过，88 批 2112 笔原生扣款及重放核验一致。另用六位小数信号、逐步二项递推与逐项累计独立核对 0 至 0.6% 五档首个正增益及最优方案，净值差小于 0.01 A。
- 任务间类型重抽率 0/0.1/0.25/0.5% 最早回本为 66/71/80/113 个任务，读取 64/64/96/128 对。稳定时 128 对用 256 次净增 3656.57 A。0.5% 下 128 对门槛 ≤10、用 175 次净增 152.16 A。约 0.5584% 以上在此搜索空间中不能回本。
- 时限和概率已知，宿主可免费按时停用。下一步给个体内部计时收费，避免将外部日程的价值归于个体。

### 2026-12-14 — B39f.19j 内部倒计时（基线 c90cff6）
- history_clock 1 项通过，两条 512 步隔离轨迹，11 批 264 笔核账与重放一致。首次 1310 A，倒计时跨过 2→1 后不再拒绝，奇偶位保持正确。
- 每次转发从 52 增至 85 A，差 33 A。相对 19i，若到期后不再多付则净增 152.16−32×174=−5415.84 A，运行完整 256 次则 152.16+174−33×255=−8088.84 A。计时正确但严重亏损。下一轮用算术更新，同时降低对照程序费用。

### 2026-12-14 — B39f.19k 算术计时与无期限传递（基线 5fd7447）
- history_arithmetic 1 项通过，177 种倒计时状态，19 批 456 笔核账与快照重放一致。首次仍为 1310 A。用同一异或程序维持日常状态时，无期限决策原生转发为 41 对 41 A，增量零。算术到期方案为 47 对 41 A，增量 6 A，低于查表的 33。
- 0.5% 重抽且 256 任务，19g 固定门槛 11 净增 34.26+255=289.26 A；19i 门槛 10 到 175 时停用、持续维护倒计时净增 152.16+174−255×6=−1203.84 A。仅当原本就在维护同一字节时可按零增量计。下一轮按这些价格重新选策略并检验期限估错的后果。

### 2026-12-14 — B39f.19l 经验的有效任务数（基线 d48c8f3）
- 按 19l 协议回归，7 项通过，118 批 2832 笔逐笔扣款与重放核对通过。针对长度、选择转发、共用位、展开、倒计时和算术六种原生风险分开验证，另含收益模型。固定外部期限、转发零增量，0/0.1/0.25/0.5/0.6% 类型重抽时最早回本分别 60/64/72/94/115 次。独立递推复核最早盈利方案读取 64/64/64/96/96 对。
- 0.5% 重抽、256 次时固定最优 128 对且大差距 ≤11 才参与，累计 +289.26 A，计时最优强制读档仍 −1196.06 A。冻结该固定表仅在 109 至 343 次间盈利，128 次 +118.46、384 次 −202.03 A。0.6% 时虽有可盈利的较短期限，256 次应放弃读档。
- 单次任务为专用两组共 512 个目标，计量批与任务收益分开。下一轮检验同均值不同期限分布，避免只按均值买历史。

### 2026-12-14 — B39f.19m 相同平均任务数的反例（基线 553903c）
- sequence_reprice 1 项通过。0.5% 重抽，固定 256 次最优读档净增 289.26 A。等概率 256±d，d=120 时只按均值的方案首次亏损，此时即便重新选表也应不读。
- 等概率 128/384 次时，均值表 −41.79 A，知道分布选择不读得 0。若事前知道长短，短期读档 +194.79、长期不读，预报最高值 97.40 A。64/448 时两边均不值得读，预报价值消失。只在不计时固定方案内比较。下一步测量预报导入成本与不准确预报的价值。

### 2026-12-14 — B39f.19n 预报的价格（基线 b039ee7）
- history_arithmetic 与 sequence_reprice 共 2 项通过，21 批 504 笔原生交易核账及重放一致。一次独立导入和长短路由实测 41 A。等概率 128/384 且 0.5% 重抽时，准确率必须超过约 85.0622% 才有余量另付供应商。
- 准确率 80/90/95/100% 的强制购买净增分别 −13.82/+18.64/+37.52/+56.40 A。90% 以上这三档短期预报读 128 对、门槛 10，长期预报不读。阈值由宿主离线求解，尚不知可靠性时下一步应检验付费试用能否靠多轮复用回本。

### 2026-12-14 — B39f.19o 付费试用（基线 65ecbed）
- sequence_reprice 1 项通过。等先验 60/95% 准确率预报源单次购买净增 −17.83 A，仅看当轮会退出。允许付费试用后按对错更新，至少有 7 轮机会才值得开始，期望买 4.23 次，净增 10.60 A。16/32/64 轮分别增 127.09/375.63/936.74 A。
- “轮”指整组独立任务的长短预报，不能和单任务混计。未扣可靠性统计的更新费，也没有免费样本。下一步实测更新并核算它是否吃掉收益。

### 2026-12-14 — B39f.19p 强制更新代价（基线 98c603d）
- history_feedback 与 sequence_reprice 2 项通过（19p2），4160 个隔离计数输入，9 批 216 笔原生交易及重放核对。只返回对错为 47 A，增加累计错误和总数为 71 A，若原有结算必需则增量 24 A。
- 逐次强制记账使开始试用门槛从 7 升至 29 轮，64 轮净增从 936.74 降为 183.65 A。独立 71 A 高于即使已知准确率 95% 时的 37.52 A，强制记账不值得。下一步允许停止更新后保留判断，仍可购买预报。

### 2026-12-14 — B39f.19q 停止更新但继续使用（基线 1e1dd49）
- DEV-B39-ARCHIVING.md 19q 定向回归 8 项通过，441 项过滤。129 批 3096 笔原生扣款逐批对账，快照重放一致。模型 64 轮前向重放核对净增、预报购买数和更新数。格式、差异空白检查通过。
- 免费/24/71 A 的开始试用门槛分别为 7/14/29 轮。64 轮附带更新时预计买 31.83 次、记 7.38 次，净增 711.06 A，强制更新仅 183.65。单独记账买 29.18 次、记 4.99 次，净增 433.87 A，强制更新则不参与。允许停止付费观察并复用已有判断，改变了高成本环境下的可行性。
- 结论限于固定可靠性、已知两种候选和同分布独立合同。冻结后的判断目前由宿主保留与执行。下一步检验可靠性会漂移时能否支付重新核验和重新学的费用。

### 2026-12-14 — B39f.20a 旧经验冻结的代价（基线 a0a9477）
- 按 DEV-B39-RECHECK.md 运行 sequence_reprice，1 项通过。两种核验价格各八档，真实类型前向传播，不变时复现 19q 的 711.06/433.87 A。每轮 1% 切换时 24/71 A 成本下净增分别 34.80/−207.65；2% 时为 −294.52/−514.60，冻结后单独损失 108.02/154.03 A。
- 预报源恶化后错误判断会持续付费。旧表也可能过早放弃恢复的来源。下一轮允许等待与重验，以实际行动收益评估。

### 2026-12-14 — B39f.20b 允许重新核验（基线 f026135）
- 依 DEV-B39-RECHECK.md 跑 sequence_reprice 1 项通过。2048 等分格点实际策略与插值上界相差至多 0.057 A。零切换复现两档基线至 0.001 A。24 A 核验、1% 切换时净增 215.08，64 轮平均核验 8.40 次、暂停后重启 3.54 次。2% 时由旧表 −294.52 转为 +41.93，平均核验 6.44 次、重启 3.03 次。5% 起所测档不参与。
- 71 A 下 0.5% 切换时仍得 96.66，1% 起所测档不买。这里已知切换率，同时修正了对旧经验的信任和复查规则。下一轮分离复查权的增益。

### 2026-12-14 — B39f.20c 单独估计重验价值（基线 cd2a358）
- sequence_reprice 1 项通过。24 A、1% 切换，允许随时间降权但不得重验的上界为 101.39 A，可重验的可执行策略 215.08，至少多 113.69 A。2% 下前者 0、后者 41.93。71 A、0.5% 时至少多 34.73。
- 24 A、2% 且还剩 64 轮时，高可靠档概率低于 960/2048 等待，960 至 1706 格购买且核验，1707 格起只购买。连续核验都正确时第 1 至 5 轮验，第 6 至 8 轮只买，第 9 轮再次核验。剩最后一轮不再验。上述为模型条件决策，不能外推为固定周期。下一步取消已知切换率。

### 2026-12-14 — B39f.20d 切换率未知（基线 b7ad4d5）
- sequence_reprice 1 项通过。慢快等概率，24 A 采用慢/均值/快的平均净增分别 171.25、186.94、151.77。误信慢速遇快速损失 43.62 A；均值策略两端仍正。完全知情上界 214.03，相对均值最多再增 27.08。
- 71 A 误信慢速在快速环境亏 296.06，事前平均 −99.70；另外两种策略均不参与，无法获得新证据。下一步比较逐次学习切换率与固定混合。

### 2026-12-14 — B39f.20e 付费样本识别切换率（基线 a6aa089）
- sequence_reprice 1 项通过，两类各 32768 条配对轨迹。均值对照慢/快 352.99/22.58 A，与精确传播相差均小于一个标准误。等权、学权重、学权重且换表相对均值的两类等权差约 +1.31/−0.74/−0.90 A，配对标准误约 1.09/1.11/1.15。未显示稳定提升。
- 换表策略平均核验 8.65/8.13 次，快变权重均值仅 0.488/0.513。真实切换率不可见，个体只用自己付费后的核验对错。额外推断尚未收费。下一步检验跨合同保留速度后验。

### 2026-12-14 — B39f.20f 跨合同保留变化速度判断（基线 ca21a66）
- sequence_reprice 1 项通过。8192 条独立链共 262144 份合同，每份 64 轮。32 份后，慢快两类的快变后验均值为 0.266/0.729，均方误差 0.139/0.132。相对每份重置，累计每份净增 5.39/7.78 A，标准误 1.24/0.51。相对均值单模型增 13.55/1.72 A，标准误 1.32/0.55。
- 多合同有助于识别切换率，但相对均值的两类平均余量仅约 7.64 A/合同，未计双模型推断成本。下一步测量简化核验、暂停和恢复程序的原生账本。

### 2026-12-14 — B39f.20g 原生恢复核验（基线 8259f8f）
- history_recheck 1 项通过，22 批 528 笔核账与快照重放一致。单字节状态 2→4→6→8→14→12→10→8→4→0。前三次暂停没有向程序传入任何对错，在第八轮复查失败降档，第九轮再错退出。
- 核验轮导入 41 A，结算 72 A（如原本必须返回对错，基线 47 A，增量 25 A）。暂停时仍须付 57 A，比仅导入多 16 A。该额外费用未计入 20b，下一步按实价评估整个有限状态策略。

### 2026-12-14 — B39f.20h 真实开销改变决策（基线 2a87d1c）
- sequence_reprice 1 项通过。按 20g 价格，原始程序在附带核验下慢/快分别 +31.56/−287.72 A。528 个重验方案中均值最高仍为 −19.04（从 2 开始，休两次，出错退出），16 个永久停验方案最高 −163.83。独立结算最高分别 −349.56/−302.00 A。应不启动。
- 20b 的正值依赖暂停时免费更新信念，不能当作原生净收益。下一步用自然出现的预报方向代替倒计时，检验不额外写状态的触发方式。

### 2026-12-14 — B39f.20i 预报方向触发（基线 ab1c5e7）
- history_recheck 与 sequence_reprice 共 3 项通过，38 批 912 笔核账及重放一致。触发链 2→4→6→8→1→1→0→1→0→10。核验后结算仍为 72 A，暂停时直接使用预报输出 41 A。未核验不传标签。
- 必需结算时最优方向方案均值 +136.95 A，固定两轮 −19.04，反事实免费两轮 +141.39。主要优势来自省下倒计时费用。独立结算最优方向方案 −222.85。原生示范为出错退出，模型最佳却为出错回到状态 2。且慢快分别 +295.67/−21.77，下一轮分开首次评估与复查失误，验证最优规则和两端风险。

### 2026-12-14 — B39f.20j 区分首次与复查（基线 0b87e91）
- history_recheck 和 sequence_reprice 共 4 项通过，49 批 1176 笔重放及核账通过。单独补测复查出错回 2 后连续四次正确才恢复。64 组 × 5 种定表权重。均值最佳方案在首次达 8 出错时退出、复查 0 出错时退回 2，慢快 +291.07/−6.60，均值 +142.24。保守方案两次出错均直接退出，慢快 +213.57/+24.84。
- 两方案共用从 2 开始的读档规则，短预报在 2/4 买 128 对且大差距 ≤11 才进入，其他状态门槛 10；长预报不读。只在结算本来必需时有此费用。下一步对两方案检查中间和外部切换率、合同长度及未计成本。

### 2026-12-14 — B39f.20k 固定规则边界（基线 6229ba5）
- history_recheck 与 sequence_reprice 共 5 项通过，54 批 1296 笔核账、重放一致。首次末档出错退出和复验失败回 2 的结算均 72 A，短期两表均 1310 A。501 个切换率 × 5 种期限 × 2 表。64 轮允许重学的最后正值在 1.95%，出错退出为 2.29%。0.5% 至 2% 扫描最低 −6.60/+24.84 A，延长到 128 轮为 +25.12/+42.29。
- 64 轮快变下保守表每核验一次只余 3.61 A，若必须独立结算两端均亏。下一轮检验仅凭合同结束时自身是否已经退出，能否学习何时保留重试机会。

### 2026-12-14 — B39f.20l 仅用退出位选择重学规则（基线 834a27f）
- sequence_reprice 1 项通过。重学表在慢快两端的 64 轮退出概率 0.729791/0.852681，保守表 0.885619/0.942667，与独立状态传播相符。用自己的结局推断快变概率时，必须按自己选用的表更新。
- 64 份合同，免费/1/5 A 更新下，相对事先固定重学表累计每份增 5.152/4.518/2.806 A，平均读取 52.16/35.83/21.00 次。5 A 情形下仅 16 份不值得学。可执行格点与上界差小于 0.0002 A/份。后验更新和传输只有假设价格。下一步实测独立读出终态并更新的价格。

### 2026-12-14 — B39f.20m 逐份付费记忆不合算（基线 1494452）
- history_recheck_transfer 与 sequence_reprice 分别通过（20m/20m2），231 个合法组合，19 批 456 笔原生扣款、重放核对。连续 8 次退出由 32 增至 48，切到保守规则，随后未退出降到 36。
- 独立价格 80 A，仅导出终态退出标志 44 A，附带增量 36 A。即使允许 20l 高精度后验及自由停验，两档在 64 份以内的报告点均无正增量。低精度原生实现不能靠这点信号支持逐份付费。下一轮集中读取多个终态，测量能否从剩余合同获益。

### 2026-12-14 — B39f.20n 一次集中读档（基线 5d29b36）
- history_recheck_bulk 1 项通过，198 个隔离输入计数，13 批 312 笔核账及重放一致。先重学，读 8/16/24/32/48/64 份终态，达到 8/14/21/27/40/53 次退出才改保守策略，费用 158/206/255/303/400/497 A。六档在总计 64 份时均亏损，最早回本为 24 份后读一次、总计 74 份。
- 128 份中 32 份时切换判断的累计净增最大（333.00 A），但每份被保存的终态只能再花 10.41 A。20l 的退出率和效用在这里取六位和五位小数，档案尚未计保留成本。下一步实测终态累积。

### 2026-12-14 — B39f.20o 补记保存开销（基线 da91585）
- history_recheck_archive 1 项通过，36 批 864 笔账与重放一致。逐份传档成本 24 份 1426 A、32 份 1924 A，另付 255/303 A 查阅。在原本须输出退出位的 44 A 基线下，增量合计 625/819 A。
- 20n 免费留档的 74 份回本改为附带 146 份、独立 352 份（24 份汇总）。128 份两档均不合算。256 份附带累积净增 566.08/664.99 A，独立仍亏。原政策冻结在前段，下一轮可直接保存退出次数，避免携带整个序列。

### 2026-12-14 — B39f.20p 累计退出次数替代整档（基线 9e39418）
- history_recheck_counter 1 项通过，1344 个隔离输入，37 批 888 笔核账与重放一致。前 23 次连续更新，末次在两种结局下分别保留和切换。更新 60 A，末次 66 A，原有退出位 44 A。
- 附带记账下 16/24 份累计方案最早均在第 100 份回本，24 份累计后 128 份净增 143.93 A，整档 −91.07。256 份最优为 48 份累计后 +1062.59。独立执行六档最早 306 份。受稳定切换率假设限制，下一轮检验合同之间变化速度也切换时如何选择。

### 2026-12-14 — B39f.20q 快慢类型也变化时的回本边界（基线 f36407b）
- 按 DEV-B39-RECHECK.md 综合复跑。9 项定向检查通过，448 项过滤。159 批 3816 笔核账与重放一致。对照 20k、20p、20o、20m2 共 140 行输出无变化。以独立四分支枚举和几何和复核全部 18 组选择及收益，显示至分位一致。rustfmt 与差异空白检查通过。
- 128 份合同，先累计 24 份，退出 ≥21 次改保守。跨合同快慢类型不变净增 143.93 A，每份 0.05% 切换时 +68.26，0.1% 已 −1.71，应不付费累计。256 份先累计 48 份，退出 ≥40 次改保守；0.1% 仍 +251.06，0.25% 最佳强制记账 −231.19，应放弃。
- 此处两类合同内可靠性切换仍分别 0.5%/2%，前述概率是合同间换类型。以原有核验结算和终态输出均必需、均匀初始类型、无限制保留选中策略为条件。下一步可检验只在接近切换门槛时继续记账能否对抗合同间漂移。

### 2026-12-14 — B39f.21a 自主记账（基线 9bd430e）
- 按 DEV-B39-BOOKKEEPING.md 运行 contract_policy，1 项通过。48 组合。128 份、0.1% 换型时，20q 的固定累计最佳 −1.71 A，16 A/次理想策略放开逐份停止及换表后 +233.17，平均记 20.01 次；36 A/次仅 +1.02，平均记 6.79 次，无重启。256 份、0.25%、16 A 时 +256.59，记 32.38 次，暂停后恢复 4.96 次。0.5% 起所测点不学。
- 16 A 仅是原生计数价格，理想策略计算尚未扣款。256 份、0.1%、16 A 最近格点比上界低 6.20 A。下一轮区分停记、换表和重启各自的贡献并检查网格精度。

### 2026-12-14 — B39f.21b 停记后恢复的价值（基线 dd8233d）
- contract_policy 1 项通过。8192 格、256 份、每份 0.25% 换型、每次 16 A 时，先记后锁定上界 12.03，允许记账期选表 68.05，停记后可换表 85.31。允许恢复的前向净增 256.64，恢复权至少贡献 171.34，平均重启 4.98 次。每份 0.1%、每次 36 A 时该下限 30.47。
- 同为 0.25% 和 16 A，2048 格还剩 128 份时，快变概率第 822 至 1704 格才付费记重学表，更低只重学，更高只保守；只剩一份时不记。下一轮简化为原生一字节停止表，计入实际执行成本。

### 2026-12-14 — B39f.21c 原生自主停止（基线 bebb4c2）
- contract_policy_meter 1 项通过，476 个隔离输入，19 批 456 笔原生订单核账与快照重放一致。第一档连续 8 次退出后返回 255，首次未退出即返回 254。中间状态继续，停止后不再送新记录。
- 22/30/38/46 字节表扣款 71/72/74/75 A，原本就要输出退出位时的增量 27/28/30/31 A。16 A 参照明显低估。下一轮按实价评估提前停止是否回本。

### 2026-12-14 — B39f.21d 按原生实价提前停止（基线 1251307）
- contract_policy_native_value 1 项通过，每环境 408 个表、两个期限、两类费用。128 份、0.1% 换型，附带时最优 (2,14,4) 累计 +60.48 A，期望记 10.54 次、21.88% 切到保守；20q 固定累计最好 −1.71。256 份同条件 (5,15,4) 得 +342.68，优于固定累计 +251.06。0.25% 两个期限均不应启动。
- 独立执行在 0.05%、256 份时同样选 (2,14,4)，+35.89。即使不带日历，按证据早停也能节约费用。下一步在实机核验获选表和动作，考察误判、触发延迟与额外成本。

### 2026-12-14 — B39f.21e 停记后实际改变复查动作（基线 f0318c4）
- contract_policy_link 1 项通过。37 批 888 笔扣账与重放无误。两张获选表每步确为增量 28/30 A。连续退出在第 14/15 次改保守，连续未退出第 1/2 次停记保留重学；同一复查失败结算随之输出退出或返回状态 2。
- 0.1% 换型下，128/256 份策略改保守时，下一份为快变的条件概率 89.46%/90.84%。但总体中停记保留重学而下一份为快变占 30.08%/19.23%。平均每付费步可再负担 5.74/16.89 A。未计跨合同保持策略与选择程序的费用。下一步评估暂停期计时及重启开销。

### 2026-12-14 — B39f.21f 付费暂停时钟（基线 2eb12da）
- contract_policy_clock 1 项通过。1785 个隔离输入、6 批 144 笔收费与重放一致。退出、未退出、退出时倒计时依次为 2、1、0，此后重新付费，从中性分数更新。独立 60 A，相对原有 44 A 每份多付 16 A，恢复后首笔为 72 A。
- 只测了计时与重新启动的成本，未实现保留连续后验。下一步把这笔费用放入允许永久停止的逆推，估算值得保留重启机会的上限。

### 2026-12-14 — B39f.21g 计时吞掉恢复收益（基线 58ad4ff）
- contract_policy_delay 1 项通过。4096 格、28 A 更新、0.1% 换型、256 份，免费至付费计时上界依次 443.65、417.29、401.83、401.83 A，禁止暂停为 401.83。512 份免费 1305.18，16 A 计时与禁止暂停均 599.15。0.25% 换型、256 份即使 1 A 时钟也不值得开始。
- 12 个期限与换型率组合中 16 A 时钟均未提高上界。不能把无限期免费维护计时视作原生能力。下一轮改查结算时已经存在的原始终态码是否能替代退出位提高信息效率。

### 2026-12-14 — B39f.21h 多读终态的价值（基线 963fb7c）
- contract_policy_signal 通过，分布守恒。h=0.1% 时 128/256 份的同价上界从 66.67/401.84 提升到 71.82/416.80 A，h=0.25% 两种信号都为零。额外分类与存储的成本尚未计入。
- 增量有限，下一轮检查二值策略的实际付费笔数尾部及硬预算。

### 2026-12-14 — B39f.21i 付费次数长尾（基线 78f3a0f）
- contract_policy_cap 通过。128/256 份时自然停记的中位次数 5/15，95 分位 35/55，99 分位 54/85。全程均值与净收益和原传播一致。
- 24 笔硬上限下，未决全留净值 −0.20/−120.29 A，末笔达到 9 分即切换可得 +41.42/+126.87 A。12 笔时两者都宜放弃启动。128 份限 64 笔略优于无上限（60.93 对 60.48），未决群体在晚期继续付费未必划算。下一轮原生验证末笔。

### 2026-12-14 — B39f.21j 预算末笔原生定案（基线 13555c7）
- contract_policy_budget 通过，5 批 120 单对账。两种表均从 23 笔走到 8 分，退出则切换，未退出则保留。原生末笔 72/74 A，扣除已有的 44 A 后为 28/30 A。隔离验证所有活跃分数和终态。
- 15.04%/34.38% 的路径到达末笔。若只在到达时另付路由费，按 21i 净值估算单次容许约 275/369 A。若每笔收费则余量小得多。外部预算器本身未计价。下一轮放宽已知变化率假设。

### 2026-12-14 — B39f.21k 未知变化率的启动选择（基线 e1b85d7）
- contract_policy_prior 通过。低变化率权重 25% 时都不启动，50% 时 128/256 份选 (1,11,5,6)/(2,14,5,6)，净值 +14.91/+72.54 A，已知 h 上限 +50.08/+203.06 A（同策略族）。75% 时 +56.36/+223.30 A。末项是预算耗尽阈值。
- 21j 固定表在两个端点分别 +92.64/−90.03、+390.28/−456.01 A。等权重选表后高变化率端仍 −60.03/−201.20 A。按最坏端点选均放弃。先验外给，下一轮量化记录识别 h 的能力。

### 2026-12-14 — B39f.21l 环境辨识能力（基线 d352efd）
- contract_policy_identify 通过。24 次连续退出记录即使保留完整序列，区分 h 的正确率也仅 50.2305%，两种提前停止前缀为 50.0502%/50.0765%。能看见真实类型也仅 52.2255%。
- 间距 5/11 份完整序列为 50.9809%/51.7276%，可见类型上限 59.6606%/67.3175%。判断当前快慢和估计切换频率是不同问题。下一轮扣掉间隔损失。

### 2026-12-14 — B39f.21m 等待的机会成本（基线 4f0b6e2）
- contract_policy 与 sequence_reprice 联跑 12 项通过，456 项过滤，67 批 1608 单账本对账通过，rustfmt 检查通过。直接计时用 21f 的增量价格，持续保留分数成本未另计。
- 128/256 份连续记净增 14.91/72.54 A，间距 2 时免费时钟强制启动 −5.77/+51.64，付费时钟 −82.78/−44.23。间距 5 甚至免费计时也均应放弃。下一轮把记录次数上限换为可用余额。

### 2026-12-14 — B39f.21n 按余额选上限（基线 d7a3d20）
- contract_policy_prior 两项通过。等权环境下增量付费，128/256 份第一次为正需 432/420 A。128 份 432 A 仅 +0.0813，难抵任何额外固定开销。独立计费到 1800 A 均未找到正收益。
- 720 A 时 128 份选 (1,11,5,2,25)，最多花 675，增 15.823 A。256 份选 (1,15,4,6,25)，最多花 700，增 83.261 A。末两项为末笔切换阈值和笔数。下一轮检查每笔维护预算的真实负担。

### 2026-12-14 — B39f.21o 内置截止笔数（基线 0da3ada）
- contract_policy_internal 通过，9 批 216 单对账。两表可达 41/60 状态，按原价格复现 21n。代表性首末状态两分支原生增量价 39/46 A，平均 6.1051/8.2235 笔。
- 原方案需要预留 975/1150 A，超出 720 A。即使补足余额，期望也降至 −57.44/−64.76 A。下一轮压缩等价状态，删掉结果已确定的尾部购买。

### 2026-12-14 — B39f.21p 提前定案的压缩表（基线 4e7077c）
- contract_policy_compact 通过，5 批 120 单对账。128 份最佳强制方案 19 节点，每笔 30 A，最坏 450 A，净 −14.61，应放弃。256 份 23 节点，最高 14、扣 7、末笔阈值 2、上限 17，每笔 31 A，最坏 527 A，净 +16.51。
- 后者两种 h 分别 +187.67/−154.65 A。比较范围限于指定搜索和四档原生表长。下一轮核对最长路径和先验误差。

### 2026-12-14 — B39f.21q 自计数路径及启动边界（基线 27ba665）
- 按 DEV-B39-BOOKKEEPING.md 合跑 16 项通过，456 项过滤。102 批 2448 单账本复核，rustfmt 与差异检查通过。最长路径第 17 笔用完 527 A，原生末笔两分支分别使后续失败核验重学或退出。
- 256 份，等权环境下平均记 5.4877 次、花 170.12 A，10.56% 切换。独立按得分枚举与几何和复现 +187.6671/−154.6536 A，等权净增 16.5068 A。约 5.54% 走到末笔。固定表需要低变化率权重超过 45.178%，单笔附加费余量 3.008 A。无共享终态输出按全价则 −224.95 A。
- 合同终态输入来自受控分支，收益由模型传播，非整段原生交易实收。初始表、先验和激活路由仍由宿主支持。后续可检验跨组共享记录能否校准启动所需的低变化率权重。

### 2026-12-14 — B39f.22a 跨组证据筛选（基线 98dea2e）
- cohort_policy_signal 通过。两环境切换率 10.5966%/10.5185%，记 256 组切换位仍不改变启动。切换后末份退出率 93.1313%/92.0535%，64 个这样的样本正确率 56.57%，对下一组值 5.037 A，256 样本值 14.938 A。
- 各组独立重抽 h 时信息增益为零。暂未扣样本费和等候时间。下一步在固定总组数中比较净收益。

### 2026-12-14 — B39f.22b 有限组数摊销（基线 b41d22f）
- cohort_policy 两项通过。相对始终运行，附带计数首次转正在 325 组（收 6，至少 5 次退出才继续），+0.32 A；512 组收 18、阈值 16，+205.19。独立计费首次正值 901 组，+0.87。256 组附带计数最佳强制值 −24.27，宜不收集。
- 21q 未校准等权基线每组 +16.5068，优于整段不启动。首次正值仅限已搜索的固定规则，假设跨组 h 不变。下一轮引入组间变化并复核价格。

### 2026-12-14 — B39f.22c 跨组经验失效（基线 8276512）
- cohort_policy 3 项通过，21 批 504 单对账。前 17 次每笔增量 16 A，末笔 22 A，第 16 次退出可把不启动改为启动。以受控终态验证，末笔路由由宿主提供。
- 512 组、收 18 条，环境固定 +205.19 A，组间互换 0.025% 尚有 +50.19，0.05% 降至 −83.39，0.1% 为 −298.76。独立重抽后仍盲用历史为 −1107.29。下一轮考察有期限的停用。

### 2026-12-14 — B39f.22d 限期停用与阈值（基线 fb1fe41）
- cohort_policy_expiry 通过。首达分布与 22c 对账。0.05% 时永久停用调阈值仍 −83.39，免费暂停最多 255 组为 −97.11。0.1% 时阈值降至 15 使永久停用改善到 −194.40，免费暂停 −198.38。
- 7 档组间变化率中，支付 16 A 时钟费的限期方案均应放弃。收满后才改变策略已负担约 294 A，下一轮提前结束采样。

### 2026-12-14 — B39f.22e 逐笔复评（基线 598bf9d）
- cohort_policy_adaptive 通过。固定 h，不用时间信号，前缀逆推与按组正推一致。每笔 16 A 的理想 48 笔上限在 256/325/512 组净增 34.86/109.93/488.47 A。按四档表价筛选后为 0/12.01/101.96 A。
- 325 组平均买 2.68 笔，512 组 5.83 笔。后者仍逊于 22b 固定方案 205.19。仅筛选各价格和截断的最优树，非所有紧凑表的全局最优。下一轮试验低价分段计数。

### 2026-12-14 — B39f.22f 两段筛查（基线 808df93）
- cohort_policy_stage 通过。第一段达标即保持 21q、否则再买，256 组 (1,1;5,5) 净 +1.35，325 组 (2,2;5,5) +18.71，512 组 (5,5;15,14) +177.56，仍低于固定 18 条。第一段未达标即放弃在 325 组为 −29.58。
- 各段均从零计数，暂按 20p 价格，路由未计价。下一轮把两个全退出门槛编成内含阶段的短表，按实际表长复核。

### 2026-12-14 — B39f.22g 原生两段短表（基线 9d3ba5d）
- 以 --lib -- cohort_policy contract_policy_longest --nocapture --test-threads=3 合跑 8 项通过，59 批 1416 单复核。12、14 字节表均实测 25 A 增量。受控输入，未执行数百整组。第一段 1 条、第二段 5 条，平均只买 1.3192 条，256 组 +0.6168，325 组 +11.21。第一段 2 条则 325 组 +14.07。
- 组间互换 0.05% 时六种组合均亏损。256 组的盈利情形只容许单条额外 0.47 A。下一轮实测空组保留状态的影响。

### 2026-12-14 — B39f.22h 显式记忆传递（基线 2675d01）
- 按 22g 过滤器合跑 9 项通过，65 批 1560 单对账，1792 个隔离输入。原样传递一字节的原生增量 13 A。这是显式传递方案，宿主持久化状态不一定需要执行此操作。
- 512 组固定采 18 条需平均传递 144.02 次，+205.19 降到 −1667.13。第一段只等一次、第二段最多五次则平均传递 2.705 次，仍有 +4.74，256 组降至 −34.55。下一轮将空组成本直接纳入取样决策。

### 2026-12-14 — B39f.22i 内生化空组费用（基线 f1fb12b）
- cohort_policy_adaptive 通过。每笔至少 25 A、未决空组 13 A，128/256/325 组在 48 笔上限参照内均放弃。512 组逆推独立得到与 22g 相同的 6 节点表，+4.74，平均 1.32 条、2.70 个空组。1024/2048 组候选 +107.61/+479.57，均与逐组正推一致。
- 将这三种策略移至组间变化 0.05% 后为 −51.15/−111.57/−958.37。需要检验若事先不知道稳定性，哪些情况值得启动。

### 2026-12-14 — B39f.22j 稳定性先验与门槛（基线 93936a4）
- 9 项通过，65 批 1560 单复核。512/1024/2048 组稳定权重首次盈利下界 91.12%/50.90%/58.94%，等权均不额外学习。权重 75% 后两者 +52.81/+120.08 A。
- 只纳入当期稳定环境首选表与两段全退出表，2048 组门槛反升可能受候选集影响。下一轮将短期表也迁入长周期检验。

### 2026-12-14 — B39f.22k 短期表迁移改变启动结论（基线 fbadb76）
- cohort_policy_adaptive 通过。新增 19 张去重候选，512/1024/2048 组门槛 91.12%/50.41%/46.25%。22j 的门槛反升受候选集限制。
- 2048 组等权由不启动改为 +24.24，选中来自 1024 组、14 笔截断的 21 节点表，按 23 节点档计价。先验 75% 的净值也从 120.08 提升到 198.25。下一轮用实际表长测价。

### 2026-12-14 — B39f.22l 迁移策略原生核账与失效点（基线 e84c5f2）
- 按 22j 过滤器合跑 10 项通过、471 项过滤，71 批 1704 单复核，147 个隔离输入，rustfmt 及差异检查通过。42 字节表实测 31 A。2048 组平均额外购买约 1.69 条、显式传递 5.84 次。稳定 +347.41 A，组间互换 0.05% 时 −298.93，先验各半平均 +24.24。变动端换成 0.1% 则平均 −81.51，应停用此表。
- 独立逆推七档差异均小于 0.01 A，固定表单一环境盈亏点约 0.0194%，一半概率稳定、另一半互换时变动端交点约 0.0578%。相对每组都运行 21q，未计宿主路由与模型选择。后续要区分环境稳定性先验从何而来、低成本更新能否覆盖一次误判。

### 2026-12-14 — B39f.23a 已有记录的辨识极限（基线 f3e65cc）
- cohort_policy_evidence 通过。修正浮点类型推断后复跑，71 个终止序列。0 与 0.05% 等权，完整已购序列辨别率 50.00042%，只看终止位 50.00041%，稳定后验 49.9895% 到 50.0166%。0 与 0.1% 也仅 50.00080%。
- 积分掉等待时间，未计时长证据。2048 组前未完成的概率上界 2.11e−78。下一轮看停用后的付费试跑能否直接改善恢复选择。

### 2026-12-14 — B39f.23b 停用后的付费试跑（基线 a97a06e）
- cohort_policy_probe 通过，按停用首达质量复核立即恢复后只剩历史费用。变动端 0.05% 时延后 1536 组试跑相对永久停用增 0.99 A，扣时钟后 −483.80。0.1% 等 255 组试跑 +2.80，扣时钟 −77.67。
- 变动端 0.25% 立即试跑相对永停 +35.97，但原方案 −162.72，合计仍亏。不能把局部改善当作值得启动。下一轮从停用后的常规重学合同取样，省掉整组试跑。

### 2026-12-14 — B39f.23c 被动首尾比较（基线 0c21591）
- cohort_policy_passive 通过。两种 h 下重学合同首尾均未退出概率 4.65077%/4.46340%。先验稳定与 0.05% 各半，64 组按双未退出次数决策，按乐观价格相对永久停用 +0.71 A；全匹配触发方案均亏损。0.1% 端 128 组 +24.35，仍未覆盖 22l 的损失。
- 此处允许免费分类并乐观假设只在首份未退出时再付费。下一轮将计数和分支落到原生账本检验。

### 2026-12-14 — B39f.23d 双未退出原生计数（基线 fa25539）
- cohort_policy_counter 通过，8 批 192 单核账。保留、加计、定案原生增量 13/19/25 A。稳定与 0.05% 等权时 91 组至少 6 次双未退出才恢复，毛增 31.0143，费用 30.8708，净增仅 0.1435 A。0.1% 与 0.25% 下虽局部改善 23.54/53.35，合计仍亏。
- 阈值通过计数初值编码，末次由宿主选择，存储和选择日期未另收费。固定组数混入许多没有首份未退出的组。下一轮改按有效样本数。

### 2026-12-14 — B39f.23e 按有效样本决定恢复（基线 9182384）
- cohort_policy_valid 通过，各层概率、首笔到达与费用一致。变动端 0.05% 时收 25 条，双未退出至少 7 条恢复，平均约等 119.75 组（限已进入停用），总期望增 7.356 A，含 22l 共 31.598。0.1% 与 0.25% 分别合计 −49.65、−102.46。
- 已付 13/19/25 A，但计有效条数仍靠宿主，多付每个观察组 3.114 A 即会抹去 0.05% 情形的增益。下一轮内置计数。

### 2026-12-14 — B39f.23f 有效样本早停（基线 468a838）
- cohort_policy_valid 通过。旧方案复现。稳定与 0.05% 等权，32 节点 11/4 表，按 41 节点价格 39 A 计费，平均每段 0.8913 个活跃观察组，期望增 2.4266，合计 +26.6686 A。0.1% 和 0.25% 端各自筛选后合计仍亏。
- 毛增按第 k 次双未退出的首次到达，费用只含两界均未到的路径。下一轮实际编译 32 节点并逆推复核。

### 2026-12-14 — B39f.23g 原生恢复表与独立复核（基线 793c2aa）
- 合跑 16 项通过，105 批 2520 单复核，224 个隔离输入。原生首份保留费 13，末份更新 35 A。11 条最长路径两种动作正确，逆推 39 A 档对账通过。0.05% 端等权恢复净增 +3.17084，合计 +27.41285，另付每个观察组超过 3.56 A 即抹去恢复增量。
- 0.1% 与 0.25% 端合计 −63.68/−133.92 A。独立正向试算显示停用后恢复率在稳定与变化情景都约 20.2%，下一轮用同一时点随机恢复排除纯时机收益。

### 2026-12-14 — B39f.23h 恢复时机匹配与信息对照（基线 d560aa2）
- 完整 2048 组复跑 --lib -- cohort_policy_matched cohort_policy_recover cohort_policy_valid --nocapture --test-threads=3，3 项通过，26 批 624 单复核。无截断与原先尾部小于 1e−18 的 6 行结果一致。按每个停用日期分配相同恢复时长分布，随机对照不看隐藏类型。
- 稳定与 0.05% 等权，约 20.22% 的停用路径恢复。相对永久停用，随机恢复毛增 −28.88472，按记录恢复 +21.26938，同费差 50.15410 A，扣费 18.09853 后实际净增 +3.17084。独立信号对照三档差均为零。说明已有信息可改善恢复选择，无法据此声称个体学会了真实切换率。
- 价格与状态转移经原生样例验证。首尾路由、未写入期间的寄存和停用后能继续做常规合同仍为宿主假设，后续检验路由成本是否超过盈亏线。

### 2026-12-14 — B39f.24a 显式路由收费（基线 c552991）
- cohort_policy_route 通过，896 个隔离输入，10 批 240 单复核。相对路由字节与完整跳过数分别为 17/26 A，Slice 复制降至 15/24。0.05% 端等权净增 −0.394/−8.416 A，优化后 +1.388/−6.633 A。
- 相对路由仍需要宿主执行相应的等待。下一轮隔离同一世界内的记忆存取价格和跨期保存。

### 2026-12-14 — B39f.24b 跨期存取与余额（基线 dac7066）
- cohort_policy_store 首跑在 255 空 tick 后读取返回 Gas。负对照确认无收入时文件仍在；加入试验夹具按已知订单交付、原生入账 100 A 后，24b2 通过。三种载荷、三档延迟读回一致，跨期快照重放一致。
- 写 3、读 2、空 tick 0 A。在同一次读写内从一字节增至两字节无额外动作费。每观察组单独存取一次则 24a 相对路由增益变为 −3.068 A。此处由夹具直接发动作，未计 VM 主动等待和读取指令。

### 2026-12-14 — B39f.24c VM 主动等待（基线 5165a3a）
- cohort_policy_wait 通过。8 条轨迹中主动等待 1/2/15/16/63/64 tick，返回正确状态，跨等待中点快照一致。无等待安装 54、运行 16 A；等待安装 74，运行增量依次 8/9/22/23/71/72 A。
- 可选 WaitLocal 会暂停当前个体，不能把 tick 直接等同于合同。下一轮把取证推迟到组结算，利用现有合同摘要执行条件读取，避免空等。

### 2026-12-14 — B39f.24d 自主条件读取（基线 1f655cb）
- cohort_policy_lookup 通过。18 条受控轨迹及末份缺失回退，余额、访问轨迹和重放一致。基线安装 45、运行 11 A。始终读取安装 139、运行 23/44，条件读取安装 135、运行 18/44。第一行输出是免费信息的毛增参照，不是基线收益。
- 末份已存时条件方案净增 10.193，对照始终读 6.667。另写末份每组 3 A 后 7.519。尚未扣安装差及跨组状态导入；下一轮测同一活跃程序跨组保留。

### 2026-12-14 — B39f.24e 跨组连续执行（基线 6f7535f）
- cohort_policy_stream 通过。16 条原生轨迹、首份退出计数对照、输入版本替换和中途重放一致。安装 135 对 75，计数基线运行 5+12×组数。附带恢复增量 3+组数+16×有效样本数，终止分支减 1。每组两字节摘要写入另付 3。
- 输入由夹具连续写入，未外送状态。此轮限制设为轨迹长度，下一轮固定上限验证提前退出，重算 60 组截止效应。

### 2026-12-14 — B39f.24f 早停与跨组上限（基线 930eec8）
- cohort_policy_stream 两项通过。固定 60 组上限，原生提前停止与交错未决轨迹逐项符合账单。进入观察后平均读 43.75 组，17.65% 恢复，14.25% 未决。稳定与 0.05% 等权时附带执行 +14.366，专用收费 −0.159。0.1% 和 0.25% 端即使共享控制总方案仍亏。
- 计入入场时安装一次，假设写入摘要只花三单位，无上游生成费。专用版仍在做不需要的退出总数统计，下一轮剔除该项。

### 2026-12-14 — B39f.24g 独立程序收费（基线 61440df）
- 24g 首次运行在安装费断言失败，修订 24g2 三项通过。1/2/9 与 10/60 的安装费分别 119/120，启动 5，运行每组 11，输入写入 3，实际有效时另付 16，提前结束减 1。
- 60 组独立版在 0.05% 端等权净增 +1.923 A，合计 +26.165，允许额外 2.23 A/观察组。0.1% 及 0.25% 端方案合计仍亏。未决时返回活跃状态由宿主默认维持停用，下一轮在 VM 内显式定案。

### 2026-12-14 — B39f.24h 到期自主定案（基线 fb65035）
- cohort_policy_stream 4 项通过。到期固定停用安装 129、到期差 1，按状态定案安装 141、到期差 7 A。双未退出 2 且末份退出不超过 1，或双未退出 3 且末份退出不超过 5 时恢复。程序只读本地计数。
- 变动端 0.05% 时两种显式定案净增 +1.742/+1.827 A，状态定案仅多 0.085。0.1%/0.25% 端合计仍亏。下一轮检查摘要未更新时会否重复计数。

### 2026-12-14 — B39f.24i 迟到输入反例（基线 a86a24a）
- cohort_policy_fresh 通过。旧版仅写一次 [1,1] 并读取四次，实际错误恢复。加序号后未写新版本、重复编号、跳号均保持停用，四条相同内容的连续序号仍可恢复。保留旧版用于反例。
- 新版安装 157，运行 4+17×组数+16×有效条数，到上限未决另加 2 A。输入每组 3。须对照按新价格重新选策略。序号由来源提供，仅验证连续性。

### 2026-12-14 — B39f.24j 校验后的启动决策（基线 6781112）
- cohort_policy_threshold 通过，逆推与 24f 正向传播对账。全部 H×M≤32 的矩形阈值中，附加校验后 H4/M8 净增 −3.99，强制观察最佳 H3/M4 也为 −3.48 A，应保留 22l 的停用决定。0.1% 及 0.25% 下局部盈利但总收益仍负。
- 上述使用等宽程序和每轮重建常量的 VM。下一轮将程序常量留在延续状态，保留相同序号校验，实测增量。

### 2026-12-14 — B39f.24k 常量复用效果（基线 1adff15）
- cohort_policy_fresh 两项通过。未校验、校验、校验且跨组复用常量的读后逻辑载荷分别 19、28、212 字节。复用版安装 208、启动 16、每次运行 11、有效样本另 7、未决到期另 2，输入写 3。迟到等三类仍拒绝。
- 全额价格下 H4/M8 再次最优，恢复净增 +1.56887 A。未向 committed 世界虚构租金。下一轮在同一计数器中比较重复发布后继续等和立即停用。

### 2026-12-14 — B39f.24l 迟到后有限重试（基线 d608381）
- cohort_policy_fresh、cohort_policy_stream、cohort_policy_delays 合跑 7 项通过。立即停用与继续等安装 208/209，旧号费 6/7。连续重复不能推进组号，60 次硬截止，晚到仍能按证据恢复。
- 第一次必达，后续独立迟到概率 0.5% 时立即停用 −0.134，重试 +1.477 A；5% 为 −6.034/+0.771；10% 两者均亏。只在等候不推进组时成立。下一轮用成串延迟复核。

### 2026-12-14 — B39f.24m 延迟成串改变选择（基线 d5f03fa）
- cohort_policy_burst 通过。按尝试次数独立传播，零相关与 24l 一致。5% 迟到，相关 0/0.9/0.99 时，立即停用 −6.034/−0.349/+1.071，继续重试 +0.771/+0.549/+0.695。相关越高，流中首次遇到迟到的机会也改变。
- 10% 迟到独立时两者均亏，相关 0.99 时立即停用 +0.595。下一轮用连续迟到次数做中间规则，检查学习开销。

### 2026-12-14 — B39f.24n 连续迟到次数是否值得记（基线 6f8d710）
- cohort_policy_streak 通过，计数器清零、阈值、60 次截止都按原生扣费验证，两个极端策略与独立传播一致。连续次数版安装 245，每次旧号 11，触发时省 1。相关 0/0.99 等权且迟到 5%，免费计数时 4 次截止 +0.902，实际仅 +0.094，原先全程重试 +0.733。
- 迟到 1/5/10% 时强制启动最佳分别 +1.390/+0.733/−0.139，均为 60 次内继续重试，10% 时放弃额外恢复。下一步对照独立传播和综合回归。

### 2026-12-14 — B39f.24o 重试盈亏点与回归（基线 3a8444f）
- 按 DEV-B39-BOOKKEEPING.md 24o 合跑，46 项通过，457 项过滤。196 批 4704 单逐批核算。rustfmt、差异检查通过；原路由试验移到 b39_routing.rs，移动前后逐字核验。增量编译缓存未能硬链接，编译器已自动复制。
- 仅针对 24k 计价、22l 稳定与 0.05% 变动等权、迟到不推进合同的设定。持续重试相对不启动恢复的盈亏点，独立迟到约 9.315%，强聚集约 9.122%，两种等权约 9.224%。阈值附近用不同传播方法交叉复核。强聚集临界点上立即停用仍 +0.677 A，不能将持续重试的盈亏点视为所有策略的退出门槛。
- 组摘要来自受控发布，未计上游生成，未支持等待期间实际合同继续推进。下一步可放宽迟到时组时钟暂停的假设。

### 2026-12-14 — B39f.25a 等待期间市场继续变化（基线 c61367b）
- 复跑见 DEV-B39-BOOKKEEPING.md 25a，cohort_policy_calendar 1 项通过，2 市场 × 2 相关 × 7 迟到率，费用沿用 24k，独立验证停止分支与 24m 相符。
- 5% 独立迟到，暂停/补发/最新分别 +0.77064/+0.78485/+0.80225 A，原先高估重试的猜想在这点被否定。强聚集分别 +0.69543/+0.69612/+0.69820，立即停 +1.07118。10% 两类持续重试均亏，强聚集立即停仍 +0.59541。缩短剩余期限也会减少亏损暴露。
- 发布方式由夹具指定，未验证自主选择。下一轮测跨段保留一次连续迟到经历是否值得。

### 2026-12-14 — B39f.25b 跨段一位记忆（基线 88a6c4f）
- 复跑见协议 25b，calendar 与 memory25 共 2 项通过。各 2 信号 × 5 训练长度 × 2 迟到率。5% 时独立/聚集每段见过旧号概率 1.7081%/0.1373%，连续旧号 0.1967%/0.1359%。连续两次在所有测试窗都未改变选择。
- 256 段见过旧号则重试，否则立即停，5% 每段多 0.089657 A，假设置位费 1 A 需复用 8 段。10% 见过则不启动，否则立即停，扣训练机会成本及置位费需 222 段。1024 段记忆饱和反而更差。
- 由宿主按已知模型计算决策，未计检测、读出和路由。下一轮只在真实入场时学习，检验提前结束训练和环境漂移。

### 2026-12-14 — B39f.25c 只在入场时学习（基线 7479860）
- 复跑见协议 25c，online25 1 项通过。80 组合各传播 2048 段，实际入场率 1.9726%。静态 5% 下连续 3 窗无迟到，平均每入场可付 6.6618 A，静态 10% 下冻结 2 窗可付 10.3908 A。
- 每段 0.1% 漂移已使所有冻结方案亏损。10% 持续修正 2 窗还可付 1.4621 A，5% 所测持续修正方案均亏。1% 以上所测均亏。固定阈值由实验设定，未扣跨窗状态维护。下一轮原生实测维护成本。

### 2026-12-14 — B39f.25d 冻结判定的原生成本（基线 3fcf0aa）
- 复跑见协议 25d，frozen25 1 项，7 条原生轨迹，8 个模型期限。首测误把寄存器编号当成字节偏移，读到保留零，首窗有旧号未返回。按 ReadBinary 状态前缀改用偏移 1，原样复测通过。
- 安装 90 A，每次写 3，首次见旧号 15 执行费，每多一窗加 7，全干净再加 1。静态 5%/10% 的 512 段预留后分别 −67.034/−30.995 A，1024 段 +5.626/+81.655，2048 段 +150.986/+306.968。
- 轨迹用相邻 tick 发布，实际段间驻留、汇总与路由不在费用中。下一轮估算知道经验年龄的价值上限。

### 2026-12-14 — B39f.25e 经验年龄与漂移（基线 77c5141）
- 复跑见协议 25e，age25 1 项，8 组各枚举间隔 1..4096。漂移 0.1% 时，即使上次确知强聚集，5%/10% 迟到率分别最多支持 54/90 段后仍见旧即停。相对忽略间隔，知道间隔每入场多 2.548/1.138 A。
- 漂移 1% 时上限缩到 5/9 段，忽略间隔时上次真值无决策收益，有间隔对无信息最多多 0.397/1.102 A。上次真值由宿主提供，时间增益差不约束所有噪声信号。下一轮去除真值，以真实可观察的无迟到经历替代。

### 2026-12-14 — B39f.25f 去除真值后的过期规则（基线 a786465）
- 复跑见协议 25f，expiry25 1 项。4 档漂移各 8 种计数 × 512 个间隔阈值，含不限时对照。静态 k=3 每入场 +7.1962 A。0.1% 漂移，仅限制最近间隔 k=3、L=43 最好 +1.79429，扣假设 1 A 后 +0.79429。1% 时仅每个间隔均受限的最优组合为正，k=2、L=3 仅 +0.00536。5% 时均不如或等于固定重试。
- 仅限 5% 迟到，阈值由外部筛选。24 系列实测单独读 2 A，下一轮按已有证据决定是否购买间隔信息。

### 2026-12-14 — B39f.25g 条件购买时间信息（基线 741cfba）
- 复跑见协议 25g，purchase25 1 项，读写各一原生动作与快照重放，4 档漂移 × 9 记忆状态。两字节写 3、读 2。5% 迟到与 0.1% 漂移时，已有记录只在连续 4 窗以上干净时读取，覆盖 33.0844%，每入场扣读费后 +1.087848 A。4/5/6 至 8 窗时见旧即停的最大间隔分别为 43/45/46 段。
- 临时写读 +0.105007，始终写入再择机读 −1.912152。静态和 1%、5% 漂移均无需查询。策略依赖已知漂移模型，未扣推断和计数成本。下一轮用个人经历估计适用范围。

### 2026-12-14 — B39f.25h 跨市场估计漂移（基线 8a66cfc）
- 复跑见协议 25h，transfer25 1 项，bookkeeping::routing 合跑 23 项通过、488 过滤。rustfmt 和差异检查通过。按 4 档等权精确传播，计数 0/8/32/128/512/1024 次入场后每入场增量 0/0.3364/0.8783/1.4047/1.7530/1.8533 A，已知漂移上限 2.0710。
- 32 次时静态 +3.8249，漂移 1% 却 −0.5266。未见真值但依赖候选概率模型、训练评估共享参数以及免费统计。下一轮给训练计价并允许根据第一次样本放弃追加。

### 2026-12-14 — B39f.25i 付费追加训练（基线 297b9f4）
- 复跑见协议 25i，budget25 1 项，24 组逐分支核对。按 128 次平稳入场，完全沿用漂移且每条成本 5 A，固定批数最优 +3.0551，条件追加 +23.5574 A，平均 1.7227 批。90% 沿用时 5 A 不买，2 A 买 1.9508 批、净 +35.0440。32 次或仅 50% 沿用均不买。
- 此处对训练付费，部署按平稳收益，遗漏空记忆起步。下一轮复核冷启动对结论的影响。

### 2026-12-14 — B39f.25j 冷启动与去静态（基线 4e39c74）
- 复跑见协议 25j，cold25 1 项，2 先验 × 2 费用 × 512 期限。路由合跑 25 项通过、488 过滤，rustfmt 与差异检查通过。四档等权 2/5 A 首次值得训练为 42/99 次后续入场。128 次、5 A 条件追加 +21.3137 对固定 +1.69348 A，静态 +388.7368，三档非静态分别 −73.7057/−161.1365/−68.6399。
- 排除静态后，2 A 到 451 次才开始购买，512 次 +2.70029，5 A 全程不买。依赖等权及漂移率沿用，尚未扣策略安装与计算。下一步计价训练控制器。

### 2026-12-14 — B39f.25k 追加控制器原生计价（基线 c8f6ca6）
- 复跑见协议 25k，controller25 1 项，128/512 次分别 78/162 条终止路径，逐条快照重放、余额与模型求和通过。表长 56/96 字节，安装 144/149 A，执行及发布期望 38.39454/49.84081。
- 128 次部署前 +21.31370 扣后 −161.08084，512 次 +332.44595 扣后 +133.60514。仅后者能摊薄安装费。下一步将每批开销放进控制器的购买判断，检验重新选择是否改善净值。

### 2026-12-14 — B39f.25l 含边际执行费的追加决策（基线 484d1f9）
- 按协议 25l 复跑，controller25 及路由合跑通过，合跑 26 项，488 过滤。7 组共 896 条原生控制器终止轨迹，另 1 组不启动。逐路径核对每批 13 A，另用 PowerShell 从合跑日志复核 7 组费用与净值。rustfmt、差异检查通过，增量缓存硬链接失败已自动复制。
- 128 次计入边际成本就不训练，256 次扣安装后 −69.63137 A 应放弃。384 次条件调整从 +30.75971 到 +31.25898，512 次从 +133.60514 到 +136.89686，后者平均批数 2.44929 降至 2.24630。
- 结论限于四档等权、漂移参数沿用、5% 迟到和受控统计。训练前部署选择由宿主核算。尚未扣上游翻转计数、编译、长期驻留及下游执行调度。下一步可让 VM 从原始旧号标记自行形成翻转数，检验剩余利润是否足以支付统计。

### 2026-12-14 — B39f.26a 逐条标记自主计数（基线 a76460d）
- 复跑见协议 26a。flags26 1 项通过，256 种输入与 3 条跨批长度，逐条验证快照、余额、返回值。8 字节诊断表安装 477 A，单批执行 71、写 24，1/2/3 批含写运行 95/177/259 A，边际 82 A。
- 逐条发布已替代 25l 的原始读写和摘要消息，不再重复扣费。标记由夹具提供。下一轮检查合并输入能否摊薄成本。

### 2026-12-14 — B39f.26b 无损合并发布（基线 f4fa111）
- 复跑见协议 26b，packed26 1 项通过，256 种输入与 3 种长度。诊断表安装 173 A，启动返回 29，含写边际 14，比逐条省 68 A；若上游还要逐条独立写读 40 A，则仍省 28 A/批，未计打包计算。驻留逻辑字节从 99 增至 603。
- 逐条版本展开 8 份读取代码可能夸大安装差距。下一步用有界循环在相同逐条输入下复测。

### 2026-12-14 — B39f.26c 循环逐条读取（基线 ee78132）
- 复跑见协议 26c，loop26 1 项通过，259 条轨迹。诊断表安装 197，含写运行 132/251/370，边际 119。三批总计 567 A，低于展开 736 A，但高于合并 244 A。
- 共用循环节省 280 安装，额外逻辑每批多 37。未证明哪种在真实决策表上最有利。下一轮按实测边际重新决策。

### 2026-12-14 — B39f.26d 替换宿主计数后的净值（基线 32a9de2）
- 复跑见协议 26d，reprice26 1 项通过。16 组含 1 个不启动，2192 条叶路径解码，按批数和动作重放 91 条原生轨迹，核对每种表的固定费。
- 256 次均不值得部署。384 次合并 +68.040 A，若每批另付 40 则 −21.922。512 次展开/循环/合并/合并加上游分别 −263.467/−57.955/+177.116/+83.651。1024 次循环 +354.190，合并 +613.852。均为模型期望。
- 合并仍依赖上游格式。下一步保持逐条输入，研究缩短训练批次能否提前盈利。

### 2026-12-14 — B39f.26e 改变逐条训练长度（基线 9520e29）
- 复跑见协议 26e，short26 1 项通过，7 种长度各三条测价轨迹和三个期限，八条基线复现。实测边际 15k−1。2 条均不买，384/512 次的已训练方案里 7 条亏损最小，分别 −142.321/−53.568 A。1024 次 8 条最佳 +354.190。
- 仍是固定长度，3 个独立市场，短批次同时减少总信息。下一轮让个体根据已有结果改变长度。

### 2026-12-14 — B39f.26f 追加前重选长度（基线 47f7bc0）
- 复跑见协议 26f，flexible26 1 项，四期限逐叶核对。扣每批 15k−1，未扣安装，调长免费时相对各期限最佳固定长度多 3.619794/2.438007/0.362409/0 A。384 次先读 6 条，其他先读 8 条，1024 次只选 8。
- 额外收益很小。下一轮把可变长度表装入 VM，验证费用会否反转。

### 2026-12-14 — B39f.26g 动态长度原生验证（基线 22497c5）
- 复跑见协议 26g，route26 1 项，四期限按可达批数和末批长度重放。追加一次多 3 A，固定费用 245/248/249/251。相对固定 8 条分别少赚 21.380/25.552/28.677/29.716 A，640 次两种均回本但固定 +43.818 高于动态 +15.141。
- 仅否定当前通用控制器的额外净值；上游窗口标记尚由夹具给出。下一步用实际版本读取来生成标记。

### 2026-12-14 — B39f.26h VM 自行生成标记（基线 d95e97f）
- 复跑见协议 26h，source26 1 项。8 窗前后各跑一次及下游一次，共 17 条。标记 01101001 的实测返回原样送入循环控制器，返回 253 即五次翻转。增加安装 19 A，执行 3 A，驻留多 8 字节。
- 读到旧版本不改变原动作。仍由宿主控制发布时间、转交输出，在不同世界重放。每窗重装时额外 22 A，部署期持续维护信号很可能吃掉全部收益。下一轮同时核算训练和部署。

### 2026-12-14 — B39f.26i 整段标记成本（基线 24467e6）
- 复跑见协议 26i，lifetime26 与 source26 2 项通过，4 种收费 × 3 个期限。两种动作报告均多安装 19、执行 3。每窗重装时 512/1024/4096 次均不训练，即使提前知道漂移率或即停可免费报告，持续更新的两个候选也均不值得选。
- 免费报告下 1024 次未扣控制器固定费 +579.190；假定安装增量全免则要到所测 4096 次才愿训练，固定费前 +375.967。关键压力来自每次都维护标记。下一轮只在前缀观察，遇旧停止学习。

### 2026-12-14 — B39f.26j 付费观察前缀（基线 0d50e67）
- 复跑见协议 26j。首测 4096 次静态传播偏离解析值超过 1e−6。几何核分母改用等价的 2d + entry·z，消除零漂移下的相消误差，保持原容差。prefix26 与 age25 2 项复测通过。
- 每次实际观察 32 A（含标记 22），10 种长度 × 3 期限。四档等权全亏，最佳 k=48 仍 −238.961/−238.012/−232.321 A，4096 次静态 +859.354 被 0.1% 漂移的 −1431.837 等抵消。下一步用其他市场样本判断是否值得启动前缀学习。

### 2026-12-14 — B39f.26k 有偿跨市场筛选（基线 358de06）
- 复跑见协议 26k，gate26 1 项，10 个候选 × 4 个期限，最多三批，每批 295 A。全选不启动；1024/4096/16384 次若先知道漂移率可分别 +1796.446/+7323.153/+29429.985 A，实际可见信号远弱于真值。
- 还未区分证据不足与采样太贵。下一步按所有三批观测结果求免费信息的价值并复核路由。

### 2026-12-14 — B39f.26l 免费信息上界（基线 0bb55b6）
- 复跑见协议 26l，information26 1 项通过。每期限完整 256³ 与压缩 8³ 种有序结果，按独立市场置换合并。4096 次两者分别 +32.782878 与 +16.871495，16384 次 +396.929169 与 +249.650237 A。
- 4096 次完整信息价值已低于第一批成本。16384 次只有完整标记的免费上界超过 295 A，尚需检验按批扣费。路由综合回归已启动，随下一轮记录结果。

### 2026-12-14 — B39f.26m 逐批付费推断（基线 b856e75）
- 26l 路由合跑 38 项通过、488 过滤。PowerShell 另核算 26d 全部 15 组账本。26m 首次链接遇运行中测试程序锁定 LNK1104，合跑结束后重试 optional26 1 项通过。逐层求和与 26l 置换合并相符。
- 16384 次强制首购，计数/顺序净 −204.030/−148.961，均不买。65536 次在未扣控制器固定及推断费时分别 +641.670/+1286.540，平均 1.912/2.017 批。4096 次都不买。下一步验证计数方案能否支付原生决策表。

### 2026-12-14 — B39f.26n 原生跨市场筛选（基线 e780725）
- 复跑见协议 26n，deploy26 1 项通过。16384 次不训练，65536 次 106 个终止路径逐叶解码，5 条原生代表（批数、动作组合）。只选观察 48 次上限或不观察，训练控制器固定费 222，扣后 +419.669738 A。
- 分档期望 +10153.758/−7003.703/−751.320/−720.056，强烈依赖静态市场。冻结此策略，完全重抽 −818.68982，沿用概率约 66.1108% 才打平。候选触及长度上限，下一步扩大范围并按沿用概率重求。

### 2026-12-14 — B39f.26o 扩展候选与重估迁移（基线 eeb6ed8）
- 复跑见协议 26o，首次扩大候选后原八个终止码不足，触发编码断言。重新划分为 29 行、24 个终止码，保留边界检查，deploy26、extend26 2 项通过，原 65536 次结果复现。
- 65536 次无需跨市场训练，直接用 58 窗上限 +676.083286 A。沿用概率 0/50/65/75% 不训练；90/100% 训练方案扣固定费后 +496.822/+634.280，都低于直接观察。两次各 64 个终止路径，原生代表 16/17 条。
- 直接方案期望受少数极端路径影响。下一轮细化相邻整数、逐档风险和真实触发概率。

### 2026-12-14 — B39f.26p 罕见切换与收益分布（基线 783f7d4）
- 复跑见协议 26p，deploy26、extend26、optional26、tail26 共 4 项通过，526 过滤。53..62 各 5 条测费轨迹，逐入场传播和几何求和一致。综合 26l 合跑与 26p 定向，共覆盖 42 个不同路由测试。格式与差异检查通过。
- 65536 次等权，邻域最佳上限 58，净 +676.083286 A，固定该上限首次转正为 17285 次。实际平均读 4.487748 次，平均成本 241.609959 A，只有 0.203642% 读满且全干净。其余约 99.796% 确定多付观察费而不改变后续动作。正均值不代表多数个体获益。
- 静态/0.1%/1%/5% 漂移分档 +9078.331/−6017.213/−186.351/−170.434；其余三档平分时静态权重须超过约 18.965%。长期结果为模型外推，原生只测有限轨迹。下一步研究个人亏损上限与罕见大收益的取舍，验证能否仅在已有记录可复用时学习。

### 2026-12-15 — 研究主线调整与 E001 开发基线（基线 1e8d66f）
- 按[后续计划](09-RESEARCH-ROADMAP.md)接续，替代 26p 末尾的默认下一步。暂停独立扩展记账模型，优先验证同一 S 程序的四组运行、状态隔离、工具来源与迁移。G0 GO，G1/G2 NO-GO，未开启正式集。
- 本地 cargo test --offline --locked -p ocee-calibration-solver --test three_family_reference，2 项通过，0 失败。三家族各 6 个协议级、各 2 个世界消息开发种子。只复核既有受限参考求解器，未运行完整工作区或正式校准。
- 下一轮执行路线图第 1 项，建立 G1 证据清单并核对开发种子 7 的四组发现与同家族迁移边界。先核实统一执行入口是否可用，缺失则先补最小初始化与重置。此轮仅调整计划，未宣称该检查已通过。

### 2026-12-15 — G1a 四组状态边界（基线 99b29d3）
- 证据与复跑见 [G1 清单](experiments/E001/G1-EVIDENCE.md)。未找到可直接复用的四组入口，基于 S14 新建同图诊断。首次编译因哈希所有权移动失败，改为复制写入字节后 2 项通过。种子 7→25，8 段主轨迹及 B 两次标签干预，实际主轨迹 121 tick，均逐步重放。A/B 两段答错，C/D 答对，B 改标签不改选择。
- C/D 发现段一致；D 迁移多占 399 字节，含 29 A 导入总 1564 A，比 C 省 2007 A。仅本地有限任务，留出输入相同，未验证独立令牌、强制权限或正式 S。下一步做新输入和失配干预。

### 2026-12-15 — G1b 四段运行与失配（基线 15f0ca4）
- 复跑见 G1-EVIDENCE.md。四组共 16 段、1 条移除指针对照。初测对照在导出时被拒，误要求导入程序和新注册指针同轮创建。改成分别验证导入或自主写入，缺原程序来源或指针写入均拒绝。重跑 g1_boundary 3 项、s14_transfer 4 项通过。
- C/D 均 4 段正确，D 比 C 共省 4897 A，换规则当段多花 193。B 的选择也按独立抽样值核验。P0/P1/P2 仅为环境，本轮未用远端服务。下一步核对统一入口的远程能力及独立参考证据。

### 2026-12-15 — G1-R1 公开任务复核

见 experiments/E001/G1-REFERENCE.md。独立受限参考求解器用公开作业完成三家族 24/24，最多 200 次查询。三项求解器测试和 11 项协议、桥接检查通过。宿主求解不计 VM，仍为开发证据。

### 2026-12-15 — G1c/d 远端配对、失败复演与对照

见 experiments/E001/G1-EVIDENCE.md。旧图 D/25 忽略 Gas 拒绝。新图四组 P2 两段及指针移位均完成，实际工作与请求相符 9/9。D 迁移比 C 省 2013 A，移位增加 2019 A。主实验未触发重发，真实回执分支另测通过。release 边界 4 项、S22 3 项和单独 debug 回执 1 项通过。下一项为协议搜索的四组权限与反馈隔离。保留 G1、G2 NO-GO。

### 2026-12-15 — G1e 协议层对照

基线 34f294a。P1/7 四组与受限入口负例通过，A/B 各探测一次，C/D 各 177 次发送完成远端计算。见 experiments/E001/G1-PROTOCOL.md 的参数、限制与复跑命令。内核定向 24 项通过，全量库尝试中断。下一项 G1f 跨家族配对。

### 2026-12-15 — G1f 跨家族与程序移除

基线 cb1ccac，G1-PROTOCOL.md 的 protocol:: 命令通过 2 项。四组 P1/7 → P2/25 加 D 无代码对照 9 段，均逐步复演。D 比 C 少 2013 A，移除后比 D 多 2042 A，C/D 各 161 次发送。仅支持计算工具的成本效应。下一步在四段中加入任务变化。

### 2026-12-15 — G1g 四段联跑

基线 576dd1a。G1-PROTOCOL.md 的 protocol:: 两项及全工作区全目标编译检查通过。C/D 都完成四段。D 修复多付 193 A，下一段节省 3090 A，合计节省 4916 A。A 有一次支出但未完成。继续检查跨轮权限误用与有费无结果的记录。

### 2026-12-15 — G1h 跨组跨世界许可

基线 e81bdcc。见 G1-PROTOCOL.md。21 段的 G1g 与 G1h 摘要逐项一致，异组与异世界许可均拒绝。协议两项及既有五项通过，脚本拒绝缺段日志。A/P2/26 有计算确认及支出但没有取回结果。下一步审计路由与解析先验。

### 2026-12-15 — G1i/j 分类先验审计

基线 e81bdcc 的并行研究分支逻辑，未改四组。G1-PRIORS.md 的 priors:: 测试在 debug、release 均通过，覆盖 48 段和复演。去掉外层固定标签增加 6 A，六种偏移展开增加 598 A。仅为公开样本分类。下一项拆分部署与执行费用。

### 2026-12-15 — G1k 分类器安装和执行分账

基线 a3917da。G1-PRIORS.md 的 priors:: 共 66 段与复演通过，全工作区全目标 cargo check 通过。循环较展开安装省 498 A，原始 P2 每次执行多 19 A。下一项让真实收发消费已观察的参数，保留未见语法闸门。

### 2026-12-15 — G1l 服务端变体

基线 5f4ff0d。见 experiments/E001/G1-OBSERVED.md。协议库 3 项通过，覆盖标签和头长变化，保留默认生成器。下一项以公开样本驱动实际发送。

### 2026-12-15 — G1m/n 观察参数投入实际收发

基线 a236d07。G1-OBSERVED.md 两项运行 11 段及复演，桥接和参考求解器 12 项通过。旧图拒绝变体，新图主动收发，迁移 D 省 2014 A，两学习组均发送 161 次。下一项用字节操作替换外层编解码。

### 2026-12-15 — G1o 普通字节收发

基线 487c838，G1-BYTES.md 中 ordinary_bytes 命中五段全部通过。原变体多 1232 A。下一项移除内层重排与查找算子，复测跨家族。

### 2026-12-15 — G1p 字段定位

基线 3e44328。G1-FIELDS.md 的 indexed_fields 通过 10 段及复演。两组均完成迁移，D 省 2012 A。下一项移除剩余的 TLV 指令。

### 2026-12-15 — G1q 无 TLV 指令收发

基线 836348a。G1-CURSOR.md 的两项检查通过，10 段世界和内层负例。D 比 C 省 2012 A，探测次数相同。下一轮反向迁移，去掉 P1 固定定界值。

### 2026-12-15 — G1r/s 双向收发

见 [双向记录](experiments/E001/G1-REVERSE.md)。同图两方向共 19 段，旧图未发送，C/D 都完成任务，D 净省 941 / 938 A。模拟器 4 项、权限检查、两项 release 双向实验、桥接 9 项、独立求解 3 项及离线工作区全目标检查通过。仍为 G1，下一项移除 P1 专用转义并复测，不外推未知协议。

### 2026-12-15 — G1t

49d8986 上运行 [逐字节实验](experiments/E001/G1-STREAM.md) 中的 stream_transfer。九段通过，P1 的 D 费用增加 15371 A，仍可跨家族取回结果。下一轮检验字段换位。

### 2026-12-15 — G1u

7582fae 上运行 [paired_positions](experiments/E001/G1-STREAM.md)，固定图失败，同图推断两种位置均成功。模拟器四项与工作区全目标检查通过。保留两字段假设，下一轮去掉 P1 的 BadBody 选择。

### 2026-12-15 — G1v

f908ca8 上运行 [acceptance_only](experiments/E001/G1-STREAM.md)。C 三段通过，P1 不再读取诊断名。24 的总开销上升，73/91 也能取回结果。下一步验证结果边界。

### 2026-12-15 — G1w

9f2cf04 上运行 [receipt_boundaries](experiments/E001/G1-STREAM.md)。一项三段重放通过，旧图已支付 24 B 却未取回结果。新图两种长度均成功，仍假定结果为四字节。下一轮复测四组迁移。

### 2026-12-15 — E001 G1x–y

e8673dd 加在途 G1x 观察器。[复跑命令、预算与分组账本](experiments/E001/G1-STREAM.md#g1x--组合干预下的迁移)。本地 release 定向五项通过。冻结图两段复现 D 移除后 SEND Gas、RECEIVE Empty、2052 InvalidCode。新图 P2/42 → P1/24 四组加移除共九段重放，发现上限 40960、迁移 16384 tick。C/D/移除分别 43952、43015、43981 A，均付 24 B 取回正确结果。另三项为权限和两种续体的发送回执测试。仅一个开发配对，G1 未过。新图未触发实际重试，下一步固定图和任务、改变初始可用 A，找出真实工作发送被拒的边界，配对禁用重试，核对是否只受理一次。

### 2026-12-15 — E001 G1z

37fdba0 上的[资源边界与扣费对照](experiments/E001/G1-STREAM.md#g1z--真实工作发送的资源边界与扣费)含复跑命令。本地 release 定向五项通过，另有一次配额测量。C / P1 Prefix / 24，三段各限 16384 tick，均复演。第二周期 12327 A 直接成功，12326 A 真实拒绝后第 2049 tick 重试成功，多耗 15 A，均只付 24 B。禁用重试则收空后故障。独立 3 tick 分叉重复发送，B 扣 24+0，第二次传输仍耗 3 A 和 30 字节带宽。未改内核或服务。单开发配对，G1 未过。下一步将拒绝点移至已扣 24 B 后的结果查询，检验能否只重试查询并取回已有结果。

### 2026-12-15 — E001 G1aa

3fedbc4 上的[已付费结果查询对照与命令](experiments/E001/G1-STREAM.md#g1aa--已付费任务的结果查询恢复)。C / P1 Prefix / 24，校准两段、验证四段，各限 16384 tick。旧图与禁用查询重试组都付 24 B 后失败。新图第三周期 20301 A，第 2381 tick 查询被拒，3073 重发，3079 取回正确结果，仅一次工作提交、一次 24 B 扣费。相对新图 20302 A 对照多耗 15 A，无拒绝时新图相对旧图多耗 851 A。定向五项及修改文件格式检查通过，未跑全量。G1 未过。下一步将资源边界移到已成功发送后的 RECEIVE，区分在途消息和发送被拒，检验能否仅恢复接收。

### 2026-12-15 — E001 G1ab

76ec4ec 上[验证结果接收](experiments/E001/G1-STREAM.md#g1ab--消息到达后接收被拒)。本地定向一项四段，另两段校准，C / P1 Prefix / 24，每段 16384 tick 上限，均复演。第三周期 24483 A 时消息 151 留在邮箱，补给后只重试接收，取回原结果。旧图、禁用组均失败。只扣一次 24 B，重试增量 15 A，保护逻辑平时多耗 4194 A。下一轮检查最终写入失败是否误报成功。G1 未过。

### 2026-12-15 — E001 G1ac

26daadd 上的[结果写入对照及复跑命令](experiments/E001/G1-STREAM.md#g1ac--结果写入与成功返回的一致性)。本地两项五段，另校准一段，C / P1 Prefix / 24，各限 16384 tick，均复演。旧图 Gas 后无对象仍返回 1。新图第三周期 25117 A 只重试写入，49131 A、24 B 完成。存储差 1 字节时只尝试一次，返回 0。下一轮验证四处拒绝能否在同一活动图连续恢复。G1 未过。

### 2026-12-15 — E001 G1ad

4f1fb66 上[连续四次资源拒绝](experiments/E001/G1-STREAM.md#g1ad--同一次运行中的连续资源拒绝)。C / P1 Prefix / 24，每段限 16384 tick。校准后本地一项两段复演及八项定向回归通过。连续段工作、查询、接收、写入均仅重试当前动作，支付 24 B，正确保存。比充足对照多 60 A 和 3638 tick。G1 未过，下一轮回到默认配额复测四组迁移与等成本移除。

### 2026-12-15 — E001 G1ae

9665cad 上[默认配额迁移与等成本移除](experiments/E001/G1-STREAM.md#g1ae--恢复保护下的迁移收益)。本地 P2/42 → P1/24，发现 40960、迁移 16384 tick 上限，一项九段复演通过。C/D/移除为 49116、48179、49145 A，D 仍省 937 A。相比 G1y 三段各增 5164 A，其中接收保护版本的增量 4194 A。工作区全目标编译检查通过，未跑工作区全量测试。下一步降低接收回执处理成本，并复验连续拒绝及最终写入判定。G1 未过。

### 2026-12-15 — E001 G1af

e51d16b 上[复用接收载荷](experiments/E001/G1-STREAM.md#g1af--复用已提取的接收载荷)。C / P1 Prefix / 24，第二周期 40000 A，每段上限 16384 tick。本地一项两段复演通过，省 3871 A，多 462 字节和 4 tick。下一轮验证连续拒绝与存储失败。

### 2026-12-15 — E001 G1ag

685ec91 上[节费图连续拒绝](experiments/E001/G1-STREAM.md#g1ag--节费图的连续拒绝与存储对照)。本地 payload_recovery 一项两段复演，C / P1 Prefix / 24，各限 16384 tick。四处恢复共 45318 A，唯一 24 B，空载荷分支额外 13 A。空间差一字节返回 0。下一轮验证默认配额迁移与其他开发种子。

### 2026-12-15 — E001 G1ah

fb26096 上[默认配额迁移和跨种子复测](experiments/E001/G1-STREAM.md#g1ah--默认配额迁移和跨种子复测)。本地 payload_transfer 一项十一段同步复演通过，发现 40960、迁移 16384 tick 上限。C/D 各省 3871 A，工具收益仍为 937 A，移除比 C 贵 30 A。73、91 均取回正确结果。工作区全目标编译检查通过，有既有警告。下一轮复核 91 自然出现的重试。

### 2026-12-15 — E001 G1ai

ef05b21 上[自然拒绝对照](experiments/E001/G1-STREAM.md#g1ai--默认资源下的自然拒绝)。本地 natural_retry 一项两段同步复演，C / 91 原序，默认配额，上限各 16384 tick。第 3192 tick 相同候选 70 被拒，关闭发送重试后 4101 tick 收空故障，开启后 6203 tick 完成，仅付 24 B。拒绝的是未知操作。下一步区分跳过候选和重发的作用，配对真实工作拒绝，不能向个体泄漏分类。开发样本按结果选择，G1 未过。

### 2026-12-15 — E001 G1aj

fd27e17 上[重试与跳过候选](experiments/E001/G1-STREAM.md#g1aj--重试还是跳过工作候选)。本地 candidate_choice 一项四段同步复演通过，C / 91 默认和 24 第二周期 12601、第三周期 40000 A，限各 16384 tick。91 跳过省 152 A，24 跳过多耗 43305 A 且失败。两次实现检查失败已保留。下一步固定 24 前移拒绝点。

### 2026-12-15 — E001 G1ak

a6805ff 上[相邻候选对照与条件成本](experiments/E001/G1-STREAM.md#g1ak--固定种子的相邻拒绝点)。C / P1 Prefix / 24，第二周期 11900 A，第三周期 40000 A，上限各 16384 tick。一项两段复演和五项定向回归通过。跳过 35 省 152 A、5 tick，两臂成功。与 G1aj 跳过 36 失败对照，限两种情景的 A 成本平衡权重约 0.350%，真实概率未知。保留有界重试。后续检验延后回访被拒候选是否能保留完成能力并减少无效探测。G1 未过。

### 2026-12-15 — E001 G1al

29f9b91 上[扫描耗尽后回访](experiments/E001/G1-STREAM.md#g1al--扫描耗尽后回访)。C / P1 Prefix / 24，本地校准一段及等长配对四段，限各 16384 tick。第二周期 12045 或 12746 A，第三周期 40000 A。回访救回被拒的 36，均只扣 24 B，但多耗 64614 A。拒绝 35 则省 128 A。下一轮限制为只试一个新候选。

### 2026-12-16 — E001 G1am

5c3a8f6 上[只前探一个候选](experiments/E001/G1-STREAM.md#g1am--只前探一个候选)。本地 RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary window_ -- --nocapture 可复跑两项。C / Prefix / 24，初校及加上限后重校各一段，三对六段同步复演，每段上限 16384 tick。第二周期 11613、12322、13031 A，第三周期 40000 A。34、35、36 短回访较立即分别 +572、−145、+1280 A。六段成功且各扣一次 24 B。单点资源压力，策略由研究者提供。继续独立验证末端游标。G1 未过。

### 2026-12-16 — E001 G1an

a9bbc43 上[末端游标对照](experiments/E001/G1-STREAM.md#g1an--末端游标对照)。本地 cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary window_end 一项，七个合成切片，各限 1000。去掉守卫后预期失败，普通 127 未中进入 128。还原后通过。未新增世界轨迹。G1am 另跑同命令将过滤器替换为 -- revisit_pair permissions，两项通过，cargo check --offline --locked --workspace --all-targets 通过，有既存警告。仍需区分连续拒绝和单次拒绝，不推断多次重试可安全扣费。G1 未过。

### 2026-12-16 — E001 G1ao

6d427da 上[连续工作发送拒绝](experiments/E001/G1-STREAM.md#g1ao--连续工作发送拒绝)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary consecutive_pressure -- --nocapture。C / Prefix / 24，首跑 17 A 低配额未造成连续拒绝。改用 12326、随后零至两期 15、恢复 12000 A，一项三段各限 16384 tick，同步复演通过。拒绝 1–3 次均恢复，B 仅一次 24。分叉额外发送仍付 A 及带宽。下一步验证已扣费后的连续查询拒绝与上限耗尽。

### 2026-12-16 — E001 G1ap

9352223 上[已扣费后的查询上限](experiments/E001/G1-STREAM.md#g1ap--已扣费后的查询上限)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary consecutive_queries -- --nocapture，一项三段各限 16384 tick，快照复演通过。第三周期 20301 A，之后一至两期 15，再给 12000。两拒上限 2、三拒上限 3 成功，三拒上限 2 返回失败，均唯一扣 24 B。仅针对 C / Prefix / 24，后续对耗尽快照做延迟重发与查询对照。

### 2026-12-16 — E001 G1aq

1044726 上[耗尽快照的延迟重发](experiments/E001/G1-STREAM.md#g1aq--耗尽快照的延迟重发)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary consecutive_queries -- --nocapture 复跑三段及两个独立宿主分叉通过。5122 tick 同帧重发与查询都花 3 A、追加 0 B，后者节省 18 字节并直接获得结果响应。G1ap 同一测试目标另用 -- consecutive_pressure resource_pressure query_pressure --test-threads=2 三项通过。cargo check --offline --locked --workspace --all-targets 通过，有既存警告。尚未验证个体终止后自行续查或服务丢失状态。下一步检查保留工作确认时能否自主恢复查询。G1 未过。

### 2026-12-16 — E001 G1ar

f01b218 上[终止后继续调度](experiments/E001/G1-STREAM.md#g1ar--终止后继续调度)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary consecutive_queries -- --nocapture。本地一项三段快照复演通过，沿用 G1ap 参数。耗尽组追加 1025 tick 无动作，已扣 24 B，确认仍在，无结果。检验退出前读取确认并限一次续查。

### 2026-12-16 — E001 G1as

a3d426f 上[退出前凭确认续查](experiments/E001/G1-STREAM.md#g1as--退出前凭确认续查)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary receipt_recovery -- --nocapture。C / Prefix / 24，两次配额未命中后以 20498、15、15、12000 A 完成一项两段各限 16384 tick 的同步复演。三拒后 2 次常规加 1 次核对续查与直接重试 3 次均成功，B 各一次 24，核对多耗 14 A。依赖未终止续体和预置策略。下一轮检验确认失配与备用耗尽。

### 2026-12-16 — E001 G1at

c914f48 上[续查的失配与额度耗尽](experiments/E001/G1-STREAM.md#g1at--续查的失配与额度耗尽)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary receipt_recovery -- --nocapture，本地一项三段同步复演及两分叉通过。原值续查成功，单比特失配不发送。第四次给 29 A，备用查询也被拒，6145 tick 退出至 7170 无动作，均唯一 24 B。另用同测试目标 -- permissions rejected_send_p1 consecutive_queries 三项通过，cargo check --offline --locked --workspace --all-targets 通过，有既存警告。限单种子、保留续体。未验证丢失续体后从持久记录重建查询。G1 未过。

### 2026-12-16 — E001 G1au

6b00400 上[原图冷启动](experiments/E001/G1-STREAM.md#g1au--原图冷启动)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary consecutive_queries -- --nocapture，一项三段和一条冷启动分叉同步复演通过。三拒上限 2 时清空 VM、反馈与返回值，原程序重交工作，至服务事件用 14888 A，服务去重后总 B 为 24。下一轮验证仅凭对象重建查询。

### 2026-12-16 — E001 G1av

1000198 上[持久字段重建查询](experiments/E001/G1-STREAM.md#g1av--持久字段重建查询)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary cold_ -- --nocapture。C / Prefix / 24 校准及三拒各一段，第三周期 40000 或 20640 A。压测冷启动同步复演只读 3 个自有对象，10 tick、785 A 内重建查询并保存结果，无工作重交，B 总计 24。冷启动由实验触发，策略为预置。下轮检验持久记录异常及写入前后失态。

### 2026-12-16 — E001 G1aw

1012c4b 上[持久写入边界与损坏对照](experiments/E001/G1-STREAM.md#g1aw--持久写入边界与损坏对照)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary cold_rebuild -- --nocapture。本地一项一段六分叉各限 64 tick，均复演通过。提交前、候选或确认损坏均无出站。已提交未消费反馈、退出后、原值重写均 785 A 恢复。各自总 B 24。另跑同目标 -- permissions rejected_send_p1 window_end 三项与 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。单种子、服务保留状态，后续检验已保存结果后的再次冷启动。G1 未过。

### 2026-12-16 — E001 G1ax

0bd97b6 上[结果保存后二次冷启动基线](experiments/E001/G1-STREAM.md#g1ax--结果保存后二次冷启动基线)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary cold_ -- --nocapture。C / Prefix / 24，原两段及四个保存后冷启动分叉同步复演。直接完成后误报失败，恢复完成后重复查询并忽略写入冲突。无工作重交，总 B 仍为 24。下一轮加入与任务及确认绑定的完成记录。

### 2026-12-16 — E001 G1ay

d617014 上[按完成记录识别已保存结果](experiments/E001/G1-STREAM.md#g1ay--按完成记录识别已保存结果)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary saved_ -- --nocapture。C / Prefix / 24，40000 或 21007 A，直接及三拒恢复两项通过。四个成功状态各重启两次，7 tick，91 或 93 A，均只读、返回 1，未追加查询、工作和扣费。增加 36 字节完成记录。下一轮检验两次写入间的失态及错配。

### 2026-12-16 — E001 G1az

dd45dbf 上[发布中断与过期记录](experiments/E001/G1-STREAM.md#g1az--发布中断与过期记录)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary saved_ -- --nocapture，C / Prefix / 24 两段通过。四次丢失 VM 均在 8 tick 内本地补写一次；四次写入冲突和 16 个错配分叉均不误报成功。各自总 B 为 24。另跑同测试目标 -- permissions rejected_send_p1 window_end 三项通过，cargo check --offline --locked --workspace --all-targets 通过，有既存警告。仅实验图，尚未验证写入完成记录前失态及换任务后的正常重开，G1 未过。
最终代码以 cold_ 过滤器复跑旧图两项，直接保存后返回 0、恢复后重复查询各自按预期复现。

### 2026-12-16 — E001 G1ba

506325f 上[同键换题基线](experiments/E001/G1-STREAM.md#g1ba--同键换题基线)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary saved_direct -- --nocapture。C / Prefix / 24，A、B、A 冷启动分别返回 1、0、1，没有新发送，总 B 为 24。下一轮引入顺序编号及完整性检查，区分旧任务与新任务。

### 2026-12-16 — E001 G1bb

894c54c 上[有序任务更替](experiments/E001/G1-STREAM.md#g1bb--有序任务更替)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_turnover -- --nocapture。原图体积超限，缩短内部标签后，一项九次交付同步复演通过。C / Prefix / 24，每期 100000 A，每段最多 4096 tick。三代各自一次有效工作、一次查询、24 B，固定四槽覆盖。两次同代重放及四次拒绝均无出站。代次是实验提供的有序输入，冷启动由宿主触发。下一轮检验切换中断。

### 2026-12-16 — E001 G1bc

2204d5a 上[换题中断](experiments/E001/G1-STREAM.md#g1bc--换题中断)。本地 RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_turnover -- --nocapture。九次交付及 B1 四个中断分叉复演通过，无重交和重复账单。登记、确认、完成三处中断后均停止，只有已发布才能成功。下一轮核验完成记录提交后能否本地接续发布。G1 未过。

### 2026-12-17 — E001 G1bd

4d16363 上[相同答案与中断补写](experiments/E001/G1-STREAM.md#g1bd--相同答案与中断补写)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_publication -- --nocapture。C / Prefix / 24 九次交付和四个中断分叉同步复演。不同任务同答案，已完成未发布时只补写，7 tick 无出站。另跑同目标 -- permissions rejected_send_p1 task_turnover saved_direct 四项及 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。确认后中断仍可能付费未取回。下一轮针对这一切点。

### 2026-12-17 — E001 G1be

d0bad7c 上[换题后凭确认恢复](experiments/E001/G1-STREAM.md#g1be--换题后凭确认恢复)。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_paid_recovery -- --nocapture。C / Prefix / 24，九次交付及中断复演通过。B1 有效确认后 339 tick，55 帧中一次有效查询，累计 48 B，无重交；损坏确认不发送。主线三代总 B 72。另跑同目标 -- permissions rejected_send_p1 task_turnover task_publication 四项及 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。下一步需区分已登记未发送与已受理无持久确认，当前均不盲重发。G1 未过。

### 2026-12-17 — E001 G1bf

69ae570 上 G1-STREAM 等时对照。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_paid_recovery -- --nocapture。C / Prefix / 24，首次公共样本不同，等时后九次交付和分叉复演通过。未提交和已受理均停止，下一轮主动查询。G1 未过。

### 2026-12-17 — E001 G1bg

aacc986 上 G1-STREAM 先查后交。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_uncertain -- --nocapture。C / Prefix / 24，九次交付及分叉复演通过。B1 未交两支各 801 tick，已受理 343 tick，均仅一次工作和一次 24 B 账单。限稳定服务及空信箱，下一轮提前到回执在途并改变答案。G1 未过。

### 2026-12-17 — E001 G1bh

fe55a93 上 G1-STREAM 确认在途。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- task_in_flight task_uncertain permissions rejected_send_p1 task_paid_recovery --nocapture 五项、cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24 增加扣费当步失态轨迹，344 tick 发布不同答案，无重交。限固定延迟与独占信箱，下一轮核对同代输入替换。G1 未过。

### 2026-12-17 — E001 G1bi

24c13a4 上 G1-STREAM 同代替换。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_in_flight -- --nocapture 一项及 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，两支替换均 8 tick 停止，无发送。已付支交还原输入与在途对照均 344 tick 恢复，累计 48 B。仍依赖服务保留与外部重新交付原输入。下一步查结果证据落盘与完成记录之间再中断。G1 未过。

### 2026-12-17 — E001 G1bj

f88ee25 上 G1-STREAM 二次失态。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_in_flight -- --nocapture 一项通过，复现负结果。C / Prefix / 24 两支均 680 tick 失败，多一次有效查询，无重交，累计 48 B。下一轮区分确认与结果证据。G1 未过。

### 2026-12-17 — E001 G1bk

7561ed9 上 G1-STREAM 区分确认与结果证据。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_evidence -- --nocapture 及同目标 -- task_tagged_series task_in_flight task_paid_recovery permissions rejected_send_p1 --nocapture，六项和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24 两支 8 tick 本地完成，损坏对照均 6 tick 停止。新格式从首代写入，未测兼容。下一轮继续中断补写和跨代恢复。G1 未过。

### 2026-12-17 — E001 G1bl

68678fa 上 G1-STREAM 第三次失态及跨代恢复。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary task_evidence -- --nocapture 及同目标 -- task_in_flight permissions rejected_send_p1 --nocapture 四项和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24 两支第三次恢复 7 tick 仅补发布。C2 等时两支 802、344 tick，任务 258 仅一次工作，三代累计 72 B。下一步对查询与证据写入施加资源压力，验证跨期恢复。G1 未过。

### 2026-12-17 — E001 G1bm

9eb109b，见 G1-STREAM 连续失态与单点拒绝。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary epoch_baseline -- --nocapture 一项通过。C / Prefix / 24 满额和三支差 1 A 对照。查询次期成功，证据与发布次期失败，均无工作重交或重复扣费。下一轮给两个写入加有界 Gas 重试。G1 未过。

### 2026-12-17 — E001 G1bn

0f9f542，见 G1-STREAM 写入重试。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary epoch_retry -- --nocapture 和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24 四支同步复演，三处各次期原样成功，累计 48 B。满额至发布多耗 3979 A。下一轮串联拒绝。G1 未过。

### 2026-12-17 — E001 G1bo

4d18b8f，见 G1-STREAM 串联拒绝。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- epoch_chain epoch_baseline epoch_retry permissions rejected_send_p1 --nocapture 五项和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，八支对照加一支串联。预置 A [24261,563,440,100000]，三次拒绝在 2048、3072、4096 恢复，累计 48 B。下一轮压低正常执行开销。G1 未过。

### 2026-12-17 — E001 G1bp

a030e64，见 G1-STREAM 降低无拒绝路径成本。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary epoch_rebuild -- --nocapture 一项五支，另跑同目标 -- epoch_chain task_evidence permissions rejected_send_p1 --nocapture 四项和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，满额至发布 21269 A，串联 [20298,563,477,100000] 均次期首步成功，工作不重交，累计 48 B。单种子，重算证据与发布各多 37、10 A。下一步测试拒绝反馈尚未处理时再次失态。G1 未过。

### 2026-12-17 — E001 G1bq

117df81，见 G1-STREAM 拒绝反馈丢失。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary epoch_lost_feedback -- --nocapture 一项三支通过。C / Prefix / 24 次期满额，拒绝与清空 VM 之间零 tick。三处均恢复，证据未落盘时有一次额外免费查询，没有重交或重复扣费。下一轮以独立分叉实测开销串联三期失态。G1 未过。

### 2026-12-17 — E001 G1br

d7989df，见 G1-STREAM 连续丢失反馈。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- epoch_cold_chain epoch_rebuild epoch_lost_feedback permissions rejected_send_p1 --nocapture 五项及 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，单条六次失态轨迹 A [20298,20843,21262,100000]，三次被拒均次期恢复，累计 48 B，多一次免费 RESULT。另含单点和保留 VM 对照。下一轮回到低配额。G1 未过。

### 2026-12-17 — E001 G1bs

f25870a，见 G1-STREAM 两期低配额。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary epoch_low_feedback -- --nocapture 一项三支和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24 后续 A [563,477,100000]。发布次期完成，查询与证据在第 4 期完成，累计均为 48 B。未保存证据时需免费重取。下一步考察恢复中途再次失态与低配额持续时的进度保存。G1 未过。

### 2026-12-17 — E001 G1bt

647ceb7，见 G1-STREAM 固定配额对照。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- repeated_epoch_baseline --nocapture 一项三支通过。C / Prefix / 24，256 tick 一期。14000 A 保留 VM 两期完成，每期失态四期均重复同样 37 帧。563 A 四期零帧。累计 48 B。下一轮持久保存查询位置。G1 未过。

### 2026-12-17 — E001 G1bu

f960870，见 G1-STREAM 保存下一候选。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- repeated_epoch_ permissions rejected_send_p1 --nocapture 四项和 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，256 tick 一期，修正完成期检查后，14000 A 每期失态三期成功，无重交，累计 48 B，563 A 未推进。下轮验证更低配额下的保存间隔。G1 未过。

### 2026-12-17 — E001 G1bv

079335e，见 G1-STREAM 保存间隔。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- repeated_epoch_spacing --nocapture 一项两支复现反例。C / Prefix / 24，64 tick、3500 A，间隔 8 连续 16 期未推进，间隔 4 第 14 期完成，但有效查询两次，累计 48 B。下一轮调整间隔验证完成期余量。G1 未过。

### 2026-12-17 — E001 G1bw

064b936，见 G1-STREAM 第五个候选与保存余量。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- repeated_epoch_ epoch_cold_chain permissions rejected_send_p1 --nocapture 六项及 cargo check --offline --locked --workspace --all-targets 通过，有既存警告。C / Prefix / 24，64 tick、3500 A，间隔 5 第 11 期单查询完成，间隔 4 第 14 期重复查询，间隔 8 在 16 期内未完成，均无重交或重复扣费。间隔为事后选择。下一步检验不同目标位置与后继任务复用。G1 未过。

### 2026-12-17 — E001 G1bx

cffb62c，见 G1-STREAM 相邻目标。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- cursor_positions --nocapture，五组协议种子、64 tick、3500 A，全完成但两支重复有效查询，累计均 48 B。下一轮按 Observe 可见配额决定暂停。G1 未过。

### 2026-12-17 — E001 G1by

d62bfcb，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- balance_positions cursor_positions --nocapture 两项十条轨迹通过。C / Prefix，64 tick、3500 A，低于 1000 A 暂停。五支均第四期完成，重复有效查询由两支降至零，每支累计 48 B。下一轮改变配额检验暂停位置。G1 未过。

### 2026-12-17 — E001 G1bz

6451988，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- balance_quota_response balance_positions cursor_positions --nocapture 三项十二条轨迹通过，cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。种子 170、64 tick、3000/3500/4000 A 首期推进 4/5/6 位，均无重复探索，累计各 48 B。下一步检验写入失败后重启的安全性。G1 未过。

### 2026-12-17 — E001 G1ca

118c8da，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- balance_failed_save balance_positions cursor_positions balance_quota_response --nocapture。种子 170、64 tick，单期 995 / 998 A 分别触发首次创建 / 更新游标时 Gas，恢复 3500 A 后均仅重探一帧，无重复工作、有效查询或扣费，第五期完成。未覆盖连续短缺或命中后证据写失败，下一轮优先检验后者。G1 未过。
本地定向四项十四条轨迹通过，其中两条为保存失败轨迹。

### 2026-12-17 — E001 G1cb

00dc52f，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- balance_evidence_loss balance_failed_save balance_positions cursor_positions balance_quota_response --nocapture 本地五项通过，含新增四条共享前缀路径及既有十四条轨迹。C / Prefix，协议 18002、64 tick。第四期 1321 A 证据写失败，恢复 3500 A 后保留 VM 仅重写，失态则重查一次。1322 A 恰好写成功后失态无重查。各支均正确发布，未重交，累计各 48 B。单查询反例已保留。下一步检验查询前预留证据写入费用能否避免该窗口。G1 未过。

### 2026-12-17 — E001 G1cc

9e8b18b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- reserve_ balance_evidence_loss --nocapture 本地三项通过（旧图四路径、新图五路径及五组正常配额，目标 31 正常支有重合）。cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。协议 18002、64 tick，查前观察 819/820/999 A 暂停，1000 A 放行并存证，失态后均单查询、无重交、累计各 48 B。正常存证增加 35 A。下一步检验不同帧编码开销下的临界余量与连续低配额停滞。G1 未过。

### 2026-12-17 — E001 G1cd

5cdac83，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- metered_reserve --nocapture 本地三项通过（六主轨迹、八分支），cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、18002、64 tick、期界失态。固定阈值在 1490 A 连停六期。v2 按发送回执调整至 924 或 928 A，恒定 1490 或首期 1490 后 1440 均第 17 期完成，无重复查询或工作。v1 临界重查反例保留。v2 恒定 1440 冷启动仍连停六期。下一步检验无历史样本时有下限的预留调整及跨种子安全性。G1 未过。

### 2026-12-17 — E001 G1ce

cb0d1c0，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- cold_reserve --nocapture 两项六条轨迹通过，替换过滤器为 metered_reserve 后旧版三项通过。cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、64 tick、每期失态，1440 A 五组前三期将无样本预留由 960 下调至 924 A，第四期开始探测，第 20–24 期完成，均无重查或重交，各 48 B。1321 A 六期停滞且先验未再下降。下一步检查长期暂停时单字节序号回绕后的恢复。G1 未过。

### 2026-12-17 — E001 G1cf / G1cg

fd74790，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- cursor_rollover stable_cursor_ --nocapture（分两次过滤，共三项三轨迹），cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、18002、64 tick，1321 A 257 期后 1440 A。旧图第 256 次打包报错，恢复仍反复探测 16。跳过无变化写入后低配额仅写三次，恢复第 17 期完成。有样本六期对照亦通过。下一轮检验后继任务接管已有游标。G1 未过。

### 2026-12-17 — E001 G1ch

9868c7a，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- successor_cursor --nocapture 一项两支通过。C / Prefix、18002、64 tick，B2 失态后 3500 A。旧图两期写冲突，复用版本提示后四期完成，三代累计 72 B。下一步检验跨任务累计保存超过单字节上限。G1 未过。

### 2026-12-17 — E001 G1ci

19905ec，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- successor_cursor stable_cursor_warm balance_evidence_loss task_paid_recovery epoch_rebuild --nocapture 六项及全工作区 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、18002、3500 A，后继任务边界三支中旧图 255 后停滞，新图两支通过。夹具由宿主付费写入构造，非 255 代任务。下一轮检查宽序号的冷启动开销。G1 未过。

### 2026-12-17 — E001 G1cj / G1ck

4bfdadf，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- wide_low --nocapture 一项三支及 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、18002、64 tick、1440 A，原双字节图冷启动停滞，减少额外拼接后第 20 期完成，序号 255 交接仍通过。下一轮检查未参与校准的目标与特殊编码开销。G1 未过。

### 2026-12-17 — E001 G1cl / G1cm

ce71a4b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- early_reserve --nocapture 一项六主轨迹、十阈值分支及 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。C / Prefix、64 tick、1440 A。三组新种子中 118618 旧图停滞，二进制回执后三组均单查询完成。下一轮检验公开样本编号也需转义时能否恢复。G1 未过。

### 2026-12-17 — E001 G1cn

1899199，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- sample_phase --nocapture 一项两支通过。118618、1440 A、64 tick，样本 17 使余额 930 降至 908，暂停四期后从 17 继续，两支第 7 / 11 期完成，无重复查询或工作。下一步减少解转义的重复计算。G1 未过。

### 2026-12-17 — E001 G1co

9248942，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- reuse_sample sample_phase --nocapture 本地三项通过，五条原生轨迹及局部 VM 输入校验。118618、1440 A、64 tick，复用字节后样本 17 期间有进度时余额由 908 提高至 937 A，三支第 4、4、6 期完成，均未重查重交。下一轮检查更广的协议位置。G1 未过。

### 2026-12-17 — E001 G1cp

6d9b41a，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- distant_results --nocapture 一项四支通过。C / Prefix、64 tick、3500 A，RESULT 63、95、125、127 均单次有效查询、每代一次工作、累计各 48 B，至多 23 期。下一步检验不固定 RemoteEval 与其他字段相对顺序的种子。G1 未过。

### 2026-12-17 — E001 G1cq

65c9418，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- unfiltered_results distant_results --nocapture 分两次过滤，两项十二条轨迹及 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。协议 300000–300007 不筛操作码，世界 24、64 tick、步 3072 起 3500 A，八支第 2–21 期完成，累计 482 帧，无重复。仍需检验最新图跨任务交接及付费前低配额。G1 未过。

### 2026-12-17 — E001 G1cr

a8edc17，见 G1-STREAM 和 G1-EVIDENCE。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- integrated_cursor --nocapture 本地两项四支通过。G1co 图复核 G1cg 长短暂停及 G1ci 两种交接，恢复无重复。下一轮在 B1 工作提交前施加低配额。G1 未过。

### 2026-12-17 — E001 G1cs / G1ct

7b8f78b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- ack_cursor_recovery prepayment_pressure --nocapture 分两次过滤，两项五支及 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。工作前低配额 22 期均停滞，补给后新图当期完成，旧图持续失态至第 25 期仍重探。G1 未过。

### 2026-12-17 — E001 G1cu / G1cv / G1cw

6aef998，见 G1-STREAM、G1-EVIDENCE。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- prior_work_pressure confirmed_pressure confirmed_fallback --nocapture 本地三项五支通过，另两项 reuse_sample_ 解码回归通过。改动文件 rustfmt 和 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。18002，64 tick，B1 提交前限额，每期失态，1440 / 3500 A 第 18 / 4 期完成，各一次工作一次有效查询，无拒绝。B2 回退验证在工作后才限额。下一步检查跨协议工作线索和无工作回执时的持续低配额。G1 未过。

### 2026-12-17 — E001 G1cx

80c1039，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- confirmed_pressure --nocapture 本地一项两支通过。B2 持续 3500 A、64 tick，工作回执支第 4 期完成，结果证据支十期未提交，六次拒绝。下一步在结果证据中保留独立工作线索。G1 未过。

### 2026-12-18 — E001 G1cy

265f56a，接续未提交的 G1cy，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- confirmed_pressure carried_pressure --nocapture 本地两项四支，cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。18002、64 tick，B1 1440 / 3500 A，B2 持续 3500 A，保留独立工作线索后两支均四期完成，旧图结果支十期未提交。下一步换工作码复验。G1 未过。

### 2026-12-18 — E001 G1cz

7d1a0c5，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- carried_protocols --nocapture 本地一项四支通过。64 tick，B1 1440 / 3500 A、B2 3500 A，300000 和 300004 均首期提交，B2 分别四期、两期完成。下一步检验较远结果码下的交接预算。G1 未过。

### 2026-12-18 — E001 G1da

40bfe4b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- carried_distant --nocapture --test-threads=4 本地三项四支。另以 confirmed_pressure carried_pressure carried_protocols 过滤回归三项八支，均通过。改动文件 rustfmt 检查及 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。步 1280 起每 64 tick 失态，3500 A 的结果码 63、125、127 两代均分别用 11、23、24 期。63 的 B1 1440 A 用 50 期，B2 3500 A 用 11 期。B2 原十期内四支均未完成，延长时间后无重复提交。下一步检验 B2 也维持 1440 A 的交接。G1 未过。

### 2026-12-18 — E001 G1db

62cdf0b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- carried_steady --nocapture --test-threads=3 本地三项三支。另以 carried_distant confirmed_pressure --test-threads=2 回归四项六支，均通过。改动文件 rustfmt 和 cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。步 1280 起每期 64 tick、1440 A，交接不调额。63、125、127 的 B1 和 B2 均分别用 50、112、114 期。仅工作线索跨代复用，结果仍逐码重探。下一步检验能否复用结果候选并在候选失效时安全回退。G1 未过。

### 2026-12-18 — E001 G1dc

18fbe25，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- remembered_ --nocapture --test-threads=2 本地两项，两个 B1 起点、五支 B2。另过滤 carried_steady_edge confirmed_pressure carried_pressure --test-threads=2 三项五支通过。改动文件 rustfmt、cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。步 1280 起 1440 A、64 tick 期首失态。63 / 127 保持时 B2 从 G1db 的 50 / 114 期缩至 3 期，改为 18 均 6 期，63 改为 64 用 52 期。新图同步调整无样本预留，不作单因素耗时归因。下一步检验旧码重映射为另一有效操作时的误判风险。G1 未过。

### 2026-12-18 — E001 G1dd

1c7bb2b，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- remembered_ --nocapture --test-threads=2 本地两项、两个 B1 起点、四支改义至 B3 和五支 G1dc 对照。另过滤 confirmed_pressure carried_pressure --test-threads=2 两项四支通过。改动文件 rustfmt、cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。1440 A、64 tick 期首失态，旧码 63 / 127 改作 Hello / Caps，结果移至 18。收到成功但结构不符的回复后，四支 B2 均 6 期纠正，B3 均 3 期直接复用。下一步检验同长有效帧的内容误判。G1 未过。

### 2026-12-18 — E001 G1de

629e7c8，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- remembered_ --nocapture --test-threads=2 本地两项通过，两个 B1 起点、两支同长误判与九支对照。1440 A、64 tick 期首失态。旧码 63 / 127 改作普通加和，正确 FOLD32 在 18 可取。B2、B3 均第 3 期错误发布，冷重启仍保留，无自主纠错。下一步检验独立内容复核。G1 未过。

cargo test --offline --locked --release -p ocee-protocol-sim 四项通过，实验文件 rustfmt、cargo check --offline --locked --workspace --all-targets 通过，有警告。cargo test --offline --locked --release -p ocee-world-kernel --lib 529/530，S29 s29_size_conditioned_liquidity_native 在 size_and_cost_fit.rs:179 失败。12 月 17 日改动前 debug 测试程序 ocee_world_kernel-b4b8a39cb9e6b6f9.exe 同过滤复现，29 行 S29_SIZE 输出一致，recovered=[]。保留该独立失败，未调整 S29。

### 2026-12-18 — E001 G1df

0d0e116，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- history_screen --nocapture 本地一项两支，改动文件 rustfmt、cargo check --offline --locked --workspace --all-targets 通过，有缓存警告。208700、每 64 tick 失态、1440 A。历史高字节规则拒绝 G1de 同长加和，B2 六期修正、B3 三期复用。未改码 B2 三期，B1 从 50 增至 54 期。下一轮挑战输入变化和高字节碰撞。G1 未过。

### 2026-12-18 — E001 G1dg

0bac390，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- history_screen --nocapture --test-threads=2。两项、两个 B1 起点、六支。普通输入两协议均通过，208700 的 0xfb00000b 在 1440 A、64 tick 失态下同时揭示误拒真值与误收错值。固定前项时两种运算通过历史字节筛查的输入集合不相交，枚举 2^24 个加和通过项复核。仅三期观测首探，下一步追踪未改码恢复。G1 未过。

### 2026-12-18 — E001 G1dh

a1fbeb8，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- ::history_screen --skip history_screen_last --nocapture 本地一项四支通过，实验文件 rustfmt 通过。208700、1440 A、64 tick 失态，延长未改码碰撞支至最多 56 期。第 50 期再次收到真值，第 51 期正确发布，比普通输入多 48 期，无重复计费。改码误收仍在。下一步检查顺序搜索遇同长错误回复。G1 未过。

### 2026-12-19 — E001 G1di

628639f，见 G1-STREAM v1–v3。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- history_screen --nocapture --test-threads=2 本地两项通过，本轮 208700 / 207090 各三支，1440 A、64 tick 失态、B2 上限十期。v2 复跑揭示 21/22 字节差异，v3 增加实收 21 字节对照。临时改码 16 和 17 分别在第四、五期误发首探拒绝的 1588851417，原支第六期正确发布 1504606851。逐期复演、账单及冷启通过。下一步隔离静态改码对公开样本的影响。G1 未过。

### 2026-12-19 — E001 G1dj

bba0a34，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- history_screen --nocapture --test-threads=2 本地两项通过，新增两种子四支。208700 / 207090，1440 A、64 tick 失态、B2 最多十期。B2 全程固定协议、相同公开样本，16 返回 SUM32 时第四期误发 1588851417，短 HELLO 对照第六期正确发布 1504606851。复演、计费、只读冷启通过。尚未验证自 B1 起固定协议或未知任务泛化。下一步检验个体能否用独立已知答案的小任务区分同长运算并计入代价。G1 未过。

### 2026-12-19 — E001 G1dk

d5c3e6f，见 G1-STREAM。RUST_MIN_STACK=16777216，cargo test --offline --locked --release -p ocee-organism-seeds --test g1_boundary -- known_answer --nocapture 本地一项三支，换用 history_screen --nocapture --test-threads=2 回归两项通过。208700，1440 A、64 tick 失态、每段上限十期。研究者提供 [0,1,0,0] 和答案 2。原图三期 3185 A 误发 1，校验图五期 5746 A 正确发布，短回复对照 5645 A。两校验支 B2 三期 3065 A 复用 18，各段各付 24 B。仅限 B0–B2，尚无自主出题证据。下一步用运算同值题检查误选是否延续。G1 未过。
