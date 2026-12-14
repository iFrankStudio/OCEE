# B39f.13 跨市场校准持续期

## 13a 迁移可见转移

基线 95f5ae0。沿用 12m 自愿试价，每批独立启动 3000 A，24 单，单价 120 A，64 行，目标第 4 单变化，验证低价 C=8、高价 H=120。个体用已付收据在 VM 更新 CC、CH、HC、HH。把历史市场相邻样本当成新市场的先验伪计数，两行各加 1 平滑。持续期取 (行总数+2)/(离开次数+1) 向下取整。按预测低价概率 p，960p>689(1−p) 则续费，否则高价暂停 clamp(D_H−1,1,3) 批，低价暂停一批。成本参数沿用 12j 实测。市场边界由宿主将四个字节原样移入冷启动记忆，重置前态和暂停，不补跨界转移，不带入资金。首批必试。

对照 HH、CC 与 HC、CH 两种训练，各两个独立市场，价格频数相同。假设前者使新市场首笔 H 后暂停，后者续费。用新市场 HHH 与 HCC 及无迁移冷启动对照，原生共 26 批，包括训练费用。核对每次 VM 输出、实付路径和独立重放，分开报告训练与部署。

## 13b 同类市场与迁移失效

两次两批训练，第三市场三批留出。枚举 128 条价格组合，每个市场独立以等概率 C/H 开始，训练和留出的对称翻转概率分别为 q、r。比较始终携带、每市清零、仅带最近市场（两次训练均支付，第二次按冷启动执行）。同时记录新市场首笔之后预测下一批低价的 Brier 均方误差、部署净值和三市合计，加入每市无记忆试价基线。假设相关环境下预测改善，但计量开销可能抵消收益。价格权重只在离线汇总使用。

## 13c 监测回本条件

用 13b 的全迁移臂逐条分拆七批净值。对无记忆试价，每次监测少 266 A，跳过高价赚 423 A、跳过低价亏 1226 A。由每条路径全期净值反推前两市场漏购类型，与最后市场的实付路径结合核对。若全期最优差仍为负，推导跨过盈亏平衡点的必要跳过比例。后续需延长市场，比较连续高价和转低冲击。

```powershell
$result=foreach($line in Get-Content experiments/E001/local/B39-13b.log){
    if($line -notmatch '^HOLD tape=(\w+) arm=0 .* path=(\S+) net=(-?\d+) full=(-?\d+)'){continue}
    $t=$Matches[1]
    $path=$Matches[2]
    $net=[int]$Matches[3]
    $full=[int]$Matches[4]
    $train=732-1649*($t.Substring(0,4).Replace('C','').Length)
    $delta=$full-$net-$train
    if($delta -notin 0,689,-960){throw 'Training discrepancy'}
    $h=[int]($delta -eq 689)
    $c=[int]($delta -eq -960)
    foreach($i in 0..2){
        if($path[$i] -eq '-'){
            if($t[$i+4] -eq 'H'){$h++}else{$c++}
        }elseif($path[$i] -ne $t[$i+4]){throw 'Receipt mismatch'}
    }
    $gain=$full-(3143-1649*$t.Replace('C','').Length)
    if($gain -ne 689*$h-960*$c-1862){throw 'Accounting error'}
    [pscustomobject]@{tape=$t;h=$h;c=$c;gain=$gain;lean=$full+5439}
}
if($result.Count -ne 128){throw 'Missing rows'}
$result | Where-Object gain -gt 0
$result | Where-Object { $_.gain -gt 0 -and $_.lean -gt 0 } | Measure-Object
```

## 13d 延长留出检验

独立手算规则枚举提示两次两批训练之后六批留出可能首次同时胜过全查表和无计时试价。用真实隔离 VM 覆盖 8、9、10 批全部 1792 条组合，保留全部赢家，比较无记忆全验证（低价 679、高价 −1897）。原生运行 CH、CH、CHCHCH 及只改留出相位的 CH、CH、HCHCHC，并与每市清零比较。共 40 批，检验净收益是否依赖持续规律及是否真的需要迁移。

## 13e 持续漏采与付费复查

从 CH、CH 两市的实付记忆开始，逐条枚举六批 C?C?C?。假设默认策略在所有隐藏位置都不买，看到完全相同的历史。对照保持首批程序不变，后续执行 12m 强制恢复配对程序，仅在间隔后奖励相邻购买。程序版本按是否市场首批预先确定，计量费相同。留出全低与交替两端各跑两臂共 24 批，检查同一记忆下恢复相邻观测能带来多少收入及其机会成本。

## 13f 第三批当下是否复查

冻结第三市场已见 C-C，保持第二批未知，未来三批不加限制。训练可见记录为 CH、C- 或 CH、C-CH，两者都只见 C→H，第二种多一次。对称翻转概率 q 采用均匀先验。对前后所有间隙和未来枚举真实价格补全，按 q 积分，条件在每市首批。假设多一次高价证据会降低配对价值。对照从不配对、恢复后总配对、12o 证据规则（当前行转高次数不超过 1 才奖励）。比较三批实际净值和低价概率，不向 VM 提供隐藏价格。两种训练仓分别由原生交易生成，后续隔离 VM 穷举并在代表路径原生复核。

复现 13a–f，13f 日志包含此前各筛选项。

```powershell
$env:RUST_MIN_STACK='16777216'
cargo test --offline --locked -p ocee-world-kernel --lib duration::transfer:: -- --nocapture --test-threads=3 *> experiments/E001/local/B39-13f.log
$log='experiments/E001/local/B39-13f.log'
$summary=foreach($line in Get-Content $log){
    if($line -notmatch '^LEDGER '){continue}
    $fields=[ordered]@{}
    foreach($pair in [regex]::Matches($line,'(\w+)=(\[[^\]]+\]|\S+)')){
        $fields[$pair.Groups[1].Value]=$pair.Groups[2].Value
    }
    $debits=@($fields.costs.Trim('[]').Split(',') | ForEach-Object {[int]$_})
    if($debits.Count -ne [int]$fields.n -or $fields.path.Length -ne $debits.Count){throw 'Length mismatch'}
    $cost=[int]$fields.setup+($debits | Measure-Object -Sum).Sum+[int]$fields.tail
    if($cost -ne [int]$fields.total){throw 'Debit mismatch'}
    $fields['credited']=[int]$fields.price*$debits.Count
    $fields['net']=$fields.credited-$cost
    [pscustomobject]$fields
}
if($summary.Count -ne 122 -or ($summary | Measure-Object n -Sum).Sum -ne 2928){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-13f.csv -NoTypeInformation -Encoding utf8
```

## 13g 经验能否迁移的条件

固定 13f 的 96 条路径结果。对照对称共享、对称重抽、两行独立共享、两行独立重抽。重抽指第三市场独立采样，前两个保持共享。观察策略不变，按不同市场模型重新积分，核对共享权重与 Rust 实现逐条一致。若跨市证据失效会使复查价值翻转，按模型混合计算临界点。

```powershell
$f=foreach($line in Get-Content experiments/E001/local/B39-13f.log){
    if($line -notmatch '^FUTURE k=(\d) tape=([CH]+) arm=(\d) path=\S+ net=(-?\d+) w=(\S+)'){continue}
    [pscustomobject]@{k=[int]$Matches[1];t=$Matches[2];arm=[int]$Matches[3];net=411+[int]$Matches[4];w=[double]$Matches[5]}
}
if($f.Count -ne 96){throw 'Incomplete'}
foreach($k in 1,2){
    foreach($model in 'shared','reset','rows','rows-reset'){
        $tot=@(0.0,0.0,0.0)
        $mass=0.0
        $cheap=0.0
        foreach($row in $f | Where-Object k -eq $k){
            $w=0.0
            foreach($hidden in 'C','H'){
                $second=if($k -eq 1){"C$hidden"}else{"C$($hidden)CH"}
                $counts=@{CC=1;CH=1;HC=1;HH=1}
                $v=1.0
                foreach($t in 'CH',$second,$row.t){
                    if($t.Length -eq 6 -and $model.EndsWith('reset')){$counts=@{CC=1;CH=1;HC=1;HH=1}}
                    for($i=1;$i -lt $t.Length;$i++){
                        $key=$t.Substring($i-1,2)
                        if(!$model.StartsWith('rows')){$key=if($key[0] -eq $key[1]){'CC'}else{'CH'}}
                        $s=$key.Substring(0,1)
                        $v*=$counts[$key]/($counts[$s+'C']+$counts[$s+'H'])
                        $counts[$key]++
                    }
                }
                $w+=$v
            }
            if($model -eq 'shared' -and [math]::Abs($w-$row.w) -gt 1e-10){throw 'Weight mismatch'}
            if($row.arm -eq 0){$mass+=$w;if($row.t[3] -eq 'C'){$cheap+=$w}}
            $tot[$row.arm]+=$w*$row.net
        }
        Write-Host $k $model $mass ($cheap/$mass) (($tot[1]-$tot[0])/$mass) (($tot[2]-$tot[0])/$mass)
    }
}
```

输出依次为训练次数、模型、可见记录概率、下批低价概率、配对净差、证据规则净差。令共享与重抽的记录概率为 Ls、Lr，配对净差为 Ds、Dr。记录出现前的重抽先验 π 须超过 −LsDs/(LrDr−LsDs) 才值得买；若使用已条件化的重抽概率，临界值为 −Ds/(Dr−Ds)。

|转高次数|模型|共享差 A|重抽差 A|先验临界|后验临界|
|---|---|---:|---:|---:|---:|
|1|对称|−194.30|327.50|37.24%|37.24%|
|1|两行|−23.45|506.70|3.81%|4.42%|
|2|对称|−422.63|94.85|83.08%|81.67%|
|2|两行|−290.47|217.26|57.34%|57.21%|

以 1/2 为先验时，四种条件下证据规则恰好选中两种候选程序中期望较高的一种。此处比较完整程序，不代表每一步的单独价值。

## 13h 从更早的成对市场学习是否应迁移

固定 13g 对称两模型，整个生命期属于共享型或重抽型，各半。每对历史市场独立抽潜在 q，共享型两市共用 q，重抽型独立。每市冷启动购买两次，只保留两次价格是否相同。两市翻转指示一致概率分别为 ∫(q²+(1−q)²)dq=2/3 和 1/2。对 n=0、1、2、4、8、16、32、64 对，按一致次数的二项分布更新模型概率。下一任务是独立的 13g 三市问题，按可见记录似然再次更新。与无历史的 1/2 先验比较条件期望提升及完美类型信息上界。额外获取一对记录相对无记忆试价要付 4×266 A。若复用既有数据，先忽略计算费给出收益上界。离线积分，无原生程序改动。

```powershell
foreach($k in 1,2){
    if($k -eq 1){$ls=1/3;$lr=1/3;$ds=-194.3;$dr=327.5}
    else{$ls=6/35;$lr=7/45;$ds=-422-17/27;$dr=94.85}
    $base=[math]::Max(0.0,($ls*$ds+$lr*$dr)/($ls+$lr))
    $limit=$lr*$dr/($ls+$lr)-$base
    foreach($n in 0,1,2,4,8,16,32,64){
        $choose=1.0
        $gain=$mass=0.0
        $buys=@()
        foreach($j in 0..$n){
            $s=$ls*$choose*[math]::Pow(2.0,$j)/[math]::Pow(3.0,$n)
            $r=$lr*$choose/[math]::Pow(2.0,$n)
            $mass+=$s+$r
            $v=$s*$ds+$r*$dr
            if($v -gt 0){$buys+=$j;$gain+=$v}
            $choose*=($n-$j)/($j+1)
        }
        if([math]::Abs($mass-$ls-$lr) -gt 1e-9){throw 'Mass mismatch'}
        $extra=$gain/$mass-$base
        if($extra -lt -1e-8 -or $extra -gt $limit+1e-8){throw 'Value bound'}
        $uses=if($extra -gt 1e-8){[math]::Ceiling(1064*$n/$extra)}else{'-'}
        Write-Host $k $n $buys.Count $extra $limit $uses
    }
}
```

输出为历史类型 k、市场对数、买入的一致计数取值个数（从零开始连续）、条件增益、完美类型信息上界、按条件平均值折算的次数。次数是静态比值，不是同一个体必然回本的期限，实际观察到该条件的频率还受市场类型影响。

## 13i 要不要再花 1064 A 买一对记录

延续 13h。考虑在开始部署前购买至多 16 对样本，部署时冻结校准结果。未来任务数 N=100、1000、2000、5000、10000，分别评估两种训练设计，各任务给定三个市场都从 C 开始。只在出现 13g 记录时改变原决策，其他路径收益差为零；各任务独立抽参数但个体类型固定。因此终点价值为 N×max(0,(1−p)LsDs+pLrDr)，p 为历史推导出的重抽概率。继续价值等于两个后继状态的加权价值减 1064。逆推每个状态是否买入，并和预先固定 0 至 16 对的最优方案比较。检查预算、信息上界和期望花费。离线规划，计算与资金占用成本未计，模型不允许部署后继续学习。

```powershell
foreach($k in 1,2){
    if($k -eq 1){$ls=1/3;$lr=1/3;$ds=-194.3;$dr=327.5}
    else{$ls=6/35;$lr=7/45;$ds=-422-17/27;$dr=94.85}
    foreach($tasks in 100,1000,2000,5000,10000){
        $v=@{};$cnt=@{};$best=0.0;$bestN=0
        for($n=16;$n -ge 0;$n--){
            $fixed=-1064.0*$n
            $choose=1.0
            foreach($j in 0..$n){
                $s=0.5*$choose*[math]::Pow(2,$j)/[math]::Pow(3,$n)
                $r=0.5*$choose/[math]::Pow(2,$n)
                $p=$r/($r+$s)
                $stop=$tasks*[math]::Max(0.0,(1-$p)*$ls*$ds+$p*$lr*$dr)
                $fixed+=($r+$s)*$stop
                $idx=20*$n+$j
                $v[$idx]=$stop;$cnt[$idx]=0.0
                if($n -lt 16){
                    $match=(1-$p)*2/3+$p/2
                    $buy=$match*$v[($idx+21)]+(1-$match)*$v[($idx+20)]-1064
                    if($buy -gt $stop){
                        $v[$idx]=$buy
                        $cnt[$idx]=1+$match*$cnt[($idx+21)]+(1-$match)*$cnt[($idx+20)]
                    }
                }
                $choose*=($n-$j)/($j+1)
            }
            if($fixed -gt $best){$best=$fixed;$bestN=$n}
        }
        if($cnt[0] -gt 16 -or $v[0]+1e-7 -lt $best -or $v[0]+1064*$cnt[0] -gt 0.5*$tasks*$lr*$dr+1e-7){throw 'Policy bound'}
        Write-Host $k $tasks $bestN ($best-$fixed) $cnt[0] ($v[0]-$fixed)
    }
}
```

输出为 k、任务数、最优固定对数、固定方案净增益、按结果停止的期望对数及净增益。

## 13j 让实付收据驱动停止程序

冻结 13i 的 k=1、1000 次、16 对上限、初始标价 1064 A。编译离线规划为个体的有限状态程序。每对两市每市两批。四张收据中高价总数为偶数等价于两市的翻转指示相同。每批 VM 读一字节状态，合并本次真实报价，写回下一状态；不提供一致标签。0 表示停止取样且不配对，1 表示停止取样且配对，其他值继续。宿主只执行状态和搬运记忆。检查所有可达继续节点与 16 种价格输入，原生跑第一对不一致即停、一直一致直到停止两种序列。用无记忆试价作逐批对照，检查实际计费是否仍支持取样。此处验证取样和部署选择输出，不模拟千次部署。

## 13k 紧凑的市场对取样程序

以 13j 的 548 A 为初始报价。利用固定的四批日程，前三批只累加高价次数，第四批按该次数和本次报价查表。继续节点占连续五个编码，0、1 仍为终态。宿主预先给出批次位置，无法看到价格后再挑版本。检查所有节点及价格组合，首先在原生 CCCH、CHCH 各一对测量两个版本合计增量成本。若价格改变，下一轮重解并检查成本自洽。

## 13l 实价规划与存储边界

按 234 A 求解，51 节点需 257 个查表条目。末节点基址 252，前三次持久写入最大 255，第四次的 256 仅作 U32 查表下标，永不直接打包。逐节点穷举 816 个输入验证。增加末张低价的 CCHC 与 HHCC 市场对，与 13k 末张高价区分。各跑一对，共 8 批。若 257 条目计费变化，重算规划动作是否改变。

## 13m 按实付价格闭环部署

以每对 244 A 规划，要求与按 234 A 得到的转移表完全相同，且实际费用逐对一致。对 CCCH、CHCH 分别重复至个体停止，预计分别 4、8 对。停止码选择后续恢复配对程序，训练市场固定为 CH、CH，部署在 CCCCCC 和 CHCHCH，各自共享本臂的取样和训练前缀。原生 48 批取样加 8 批训练加 24 批部署，核对同一可见前缀后的实际买入决定。1000 次任务收益只作模型期望，不把单条轨迹外推为盈利。

## 13n 还原全体部署机会

三市各自首批 C，其余 7 位遍历 128 条。两次训练始终按 13a，第三市场开头共用入口、随后采用配对或不配对，与 13m 的程序安装时点一致。隔离 VM 分别加权共享和重抽，核对 13f 条件概率与局部净差，汇总全体任务净差。对 13m 的停止策略正向传播两种市场下的到达概率、配对概率与平均采样费。若收益反转需调整校准目标。

```powershell
function Get-StopResult([double]$shared,[double]$reset,[double]$fee){
    $v=@{};$buy=@{}
    for($n=16;$n -ge 0;$n--){
        foreach($j in 0..$n){
            $i=20*$n+$j
            $p=1/(1+[math]::Pow(2,$j)*[math]::Pow((2/3),$n))
            $stop=(1-$p)*$shared+$p*$reset
            $v[$i]=[math]::Max(0.0,$stop)
            $buy[$i]=[int]($stop -gt 0)
            if($n -lt 16){
                $m=(1-$p)*2/3+$p/2
                $take=$m*$v[($i+21)]+(1-$m)*$v[($i+20)]-$fee
                if($take -gt $v[$i]){$v[$i]=$take;$buy[$i]=2}
            }
        }
    }
    foreach($same in (2/3),0.5){
        $reach=@{0=1.0}
        $pairs=$paired=$mass=$nodes=0.0
        foreach($n in 0..16){
            foreach($j in 0..$n){
                $i=20*$n+$j
                $w=$reach[$i]
                if(!$w){continue}
                if($buy[$i] -eq 2){
                    $pairs+=$w
                    $nodes++
                    $reach[($i+21)]+=$w*$same
                    $reach[($i+20)]+=$w*(1-$same)
                }else{
                    $mass+=$w
                    $paired+=$w*$buy[$i]
                }
            }
        }
        if([math]::Abs($mass-1) -gt 1e-9){throw 'Mass mismatch'}
        Write-Host $same $nodes $pairs $paired $v[0]
    }
}
Get-StopResult (-194300/3) (327500/3) 244
Get-StopResult (-70388.09523809526) 96113.88888888891 244
```

输出为一致概率、可达节点数、平均购买对数、终止配对概率、按原目标的最优值。用原策略评估全路径时，两类市场各自配对率乘以全体净差再减 244×期望对数；取平均后扣除无样本最优固定方案。

## 13o 允许退出整套计量

沿用 13n 全部 128 条路径，加入始终无记忆试价、始终查表、始终验证。比较两种监测策略与三种免计量备选的完整十批净值。统计真实计量次数，按冻结策略返还每次 0 到 266 A 的计量费，计算打平无记忆试价所需的单位返还。若两种潜在类型下同一免计量策略均占优，则任何历史更新也不值得为此选择额外购买样本。用原生代表市场核对免计量动作开销。允许退出的是市场序列开始前的策略选择，未穷尽批中策略。

## 13p 按新费用重新选择续费门槛

冻结策略的返还上界没有改变选择。现在重新编译个体判据，单位计量成本 f 取 0、10、47、137、266 A（后两档低成本仅作情景，不宣称可用缩小程序替代完整计量）。仅当 p×1649>423+f 才续费。仍枚举 13n 的 128 条组合，比较两种配对规则。用 266 A 档核对 13n 旧结果，用 0 档检查重定价能否消除差距。价格只影响净收益和门槛，按旧实付收据驱动隔离 VM。

## 13q 短期信息价值上界

给离线规划器完整生成模型和首批必低的知识，每个未知批次任选查表、全验证、无记忆试价、付费试价留存收据。前三者不向未来提供信息，第四者按实付价格分支。枚举 7 位隐藏价格，不使用未来真值作选择。动态规划同时保留不买时的共同后继价值与买时两种可见后继价值。分别以共享、重抽、各半混合三种先验评估。报告相对于同样知道市场起始状态的最优不观测基线的增益、期望观测数和最高值得购买的整数单价。作为动作集内的免费推理上界，不等同于实付 VM。

## 13r 只导出本次收据

用 Calibrate 做相同交易，把循环已有的末次付费报价送到 done，追加单字节到返回日志。无内存导入、无预测、无计数。原生 C/H 各跑含导出和无导出两臂，核对实际报价和交易路径，拆分安装与结束增量。若低于 13q 上限，还要计入使用记忆的费用。

## 13s 一字节程序选择

在 13r 增加分类和下一程序选择表，把本次报价直接转换为两种不同的后继程序编号，不由宿主解读原始价格。低高价各跑一批，交换两个编号再各跑一批，核对同一价格按不同程序得到不同后继。测量完整分支费用，和 13q 阈值比较。宿主按编号安装程序的框架与 12 系列相同，未模拟个体编译程序的费用。

## 13t 把短期决策树交给 VM

冻结共享模型、22 A 边际费。把 13q 递推得到的选择编成若干固定动作段，监测时由 13s 程序直接输出后继段号。每市首批已知 C，双方均全验证。其他批不读宿主标签，免计量时按事先选定段顺序执行，无价格反馈。原生测每个分支两种价格、三种无记忆动作两种价格，用逐批独立世界允许的完全相同转移缓存复算全部 128 种组合，再独立原生串跑全低和前三个未知批高、其余低两条十批链。检验加权收益对上动态规划，及重抽和混合市场的损失。模型、起始信息和动作段均由研究者事先提供，未计离线求解费。

## 13u 是否值得专门学习市场共享性

用 13t 的两型实际收益差，比较采用低成本监测树和完全不监测。校准沿用实测 244 A/对，16 对预算，先验两型等权，在部署前决定是否购买更多市场对。先验阈值、N=1000 的价值和首个值得采样的整数任务数以 13n 的递推重算。计费不随程序表长度调整，只是灵敏度分析。检查既有历史免费复用的临界一致次数。

将 13n 的 Get-StopResult 在第一个 foreach($same...) 前加 `if($quiet){return $v[0]}`，随后执行以下命令。

```powershell
$loss=7712/90
$quiet=$true
$lo=0;$hi=100000
while($hi-$lo -gt 1){
    $n=[math]::Floor(($lo+$hi)/2)
    $v=Get-StopResult (11.75*$n) (-$loss*$n) 244
    if($v -gt 0){$hi=$n}else{$lo=$n}
}
$quiet=$false
Write-Host $hi (11.75/(11.75+$loss))
foreach($n in 1000,$lo,$hi,10000){
    Write-Host $n
    Get-StopResult (11.75*$n) (-$loss*$n) 244
}
foreach($n in 6,7,8,12,16){
    $min=[math]::Floor([math]::Log(($loss/11.75)*[math]::Pow(1.5,$n),2))+1
    Write-Host $n $min
}
```

## 13v 从校准直达放弃或启用监测

用 13t 全体收益差替换原 13m 局部目标。固定每对最高报价 244 A 和 16 对预算。N=1000 应直接输出不采样、不监测，N=10000 验证两种极端历史各自实际停止点。逐对用 13k 计量，实付不得超过报价。终态 1 进入 13t 监测树，0 进入免监测 V R V R V R R R R R。两臂原生串跑相同全低部署。计入校准增量，不把单条收益当作万次实证。

分组复核。13f 的六项加 13v 的十一项覆盖本系列实验。重新生成时先设置 RUST_MIN_STACK=16777216，用 13f 的命令把筛选词替换为 transfer::sampling:: 并写入 B39-13v.log。13f 原始版本的六项可在 ab5d545 复现。现版本单次运行 duration::transfer:: 包含全部十七项，单文件核账时把下列 $log 改成对应日志路径。

```powershell
$log=@('experiments/E001/local/B39-13f.log','experiments/E001/local/B39-13v.log')
$summary=foreach($line in Get-Content $log){
    if($line -notmatch '^LEDGER '){continue}
    $fields=[ordered]@{}
    foreach($pair in [regex]::Matches($line,'(\w+)=(\[[^\]]+\]|\S+)')){
        $fields[$pair.Groups[1].Value]=$pair.Groups[2].Value
    }
    $debits=@($fields.costs.Trim('[]').Split(',') | ForEach-Object {[int]$_})
    if($debits.Count -ne [int]$fields.n -or $fields.path.Length -ne $debits.Count){throw 'Length mismatch'}
    $cost=[int]$fields.setup+($debits | Measure-Object -Sum).Sum+[int]$fields.tail
    if($cost -ne [int]$fields.total){throw 'Debit mismatch'}
    $fields['credited']=[int]$fields.price*$debits.Count
    $fields['net']=$fields.credited-$cost
    [pscustomobject]$fields
}
if($summary.Count -ne 370 -or ($summary | Measure-Object n -Sum).Sum -ne 8880){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-13-all.csv -NoTypeInformation -Encoding utf8
```

## 13w 历史失效的临界概率

固定 13v 的策略和 238 A 实价。在校准与一万次部署之间以 ε 概率一次性切换到相反的潜在市场类型，部署后不再改变。把 13n 前向递推用于两种初始类型，核对取样对数和监测率。用实际费用重估零切换增益和首次变负的位置。比较预知 ε 时按 244 A 报价重新决策的结果，仅作敏感性估计。

使用 13n 的 Get-StopResult 原函数，ps、pr 和对数系数取自第一条调用的输出。

```powershell
$a=117500
$b=-77120000/90
Get-StopResult $a $b 244
$ps=0.15538391414296104
$pr=0.0098419189453125
$cost=238*(9.257999511739817+5.564361572265625)/2
$gain=($ps*$a+$pr*$b)/2-$cost
$slope=($ps-$pr)*($a-$b)/2
Write-Host $cost $gain ($gain/$slope)
foreach($e in 0.02,0.04,0.05,0.1){
    Write-Host $e ($gain-$slope*$e)
    Get-StopResult ($a*(1-$e)+$b*$e) ($b*(1-$e)+$a*$e) 244
}
```

两种类型各占一半。以 238 A 实付计算的旧策略净增益和按 244 A 预算重新优化的保守估算如下，单位 A。两列费用不同，不能将两列差额归因于优化本身。

|切换概率|旧策略|知风险后按报价规划|
|---:|---:|---:|
|0|3148.23|3103.76|
|0.02|1730.08|1707.37|
|0.04|311.94|520.27|
|0.05|−397.13|71.43|
|0.10|−3942.50|0|

以上均为相对于不取样不监测的增量。不同于 13u 的后验重抽阈值，此处 ε 指取样结束后潜在类型发生切换的概率。
