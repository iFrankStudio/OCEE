# B39f.14 学习旧经验失效的风险

## 14a 跨期观测的含义

基线 41012ed。沿用 13h、13w。每段历史有前后两期，每期两个市场各两批，首批等概率，第二批由翻转率决定。每期共享型两市共用均匀翻转率，重抽型分别独立；不同期重新抽参数。初始类型等概率，跨期以 ε 切换类型。不同段独立，ε 固定。个体仅知分期位置与生成模型，不知类型或切换标签。

同一期两市翻转指示一致，等价于四张收据高价次数为偶数，在两型下概率分别 2/3、1/2。两期指示不同等价于八张收据总高价次数为奇数。未换型时不同概率 (4/9+1/2)/2=17/36，换型时 1/2。因此观测不一致率为 (17+ε)/36。不得把一次不一致当成真实换型。

VM 以单字节保存 9×不一致段数，每段前七批累加高价次数，末批按奇偶更新。最多 16 段。枚举每个可达计数及所有 256 种价格输入，并在两段真实价格 CHCH/CCCH、CCCH/CHCC 上连续执行 16 批。核对收据、记忆、计量成本及逐 tick 重放。交易条件与 13a 一致，相对无记忆试价计增量费用。

## 14b 风险估计与先验锁定

先检验两个候选 ε=0、0.1，初始等权，真实风险在生命期固定。按历史不一致段数的二项似然更新。比较下一万次任务启用 13v 的整套采样与决策、或直接不监测。13w 已计后续取样成本，两型初始各半，与旧记录独立。先只考虑历史 1、8、16 段，枚举所有计数和条件收益，核对完美识别风险的回报上限。扩展至 64、256、1024 段仅作离线灵敏度分析，不超范围写入 VM。

```powershell
function Measure-RiskEvidence([double]$low,[double]$high,[int]$n){
    $a=3148.228492110646
    $b=-3942.4966572547933
    $gain=$mass=$on=0.0
    $logChoose=0.0
    $cut=-1
    foreach($j in 0..$n){
        $stable=[math]::Exp($logChoose+$j*[math]::Log($low)+($n-$j)*[math]::Log(1-$low))
        $fragile=[math]::Exp($logChoose+$j*[math]::Log($high)+($n-$j)*[math]::Log(1-$high))
        $post=0.1/(1+[math]::Exp($j*[math]::Log($low/$high)+($n-$j)*[math]::Log((1-$low)/(1-$high))))
        if([double]::IsNaN($post)){throw 'Undefined posterior'}
        if($j -eq 0){$min=$post}
        $mass+=($stable+$fragile)/2
        $v=($stable*$a+$fragile*$b)/2
        if($v -gt 0){$gain+=$v;$on+=($stable+$fragile)/2;$cut=$j}
        if($j -lt $n){$logChoose+=[math]::Log(($n-$j)/($j+1))}
    }
    if([math]::Abs($mass-1) -gt 1e-8 -or $gain -gt $a/2){throw 'Bounds'}
    Write-Host $n $min $post $cut $on $gain
}
foreach($n in 1,8,16,64,256,1024){Measure-RiskEvidence (17/36) (17.1/36) $n}
```

输出为段数、后验风险均值上下限、最后一个启用计数（−1 表示全不买）、启用概率、后续万次任务的平均增益。初版用两个概率相除，在 1024 段全不一致时两者都下溢，出现 NaN。改为对数似然比并重跑，增加非数检查。

## 14c 同期多对证据

保持每段两期的类型独立切换模型。每期 m 对市场，给定类型每对独立抽参数。每期用等先验最大似然分类，若 j 对一致时 (2/3)^j(1/3)^(m−j) 大于 (1/2)^m 判为共享；只保留两次分类是否相同。先固定 128 张历史收据，在 m=1、2、4、8、16 间分配，再固定 16 段。按二项分类混淆概率精确校正误判，比较复用历史的期望净增益。

在 14b 定义函数后执行以下命令。另加 32、64 对两档作固定段数的高信息参照。

```powershell
foreach($m in 1,2,4,8,16,32,64){
    $s=$r=0.0
    $choose=1.0
    foreach($j in 0..$m){
        $x=[math]::Pow(2,$j)/[math]::Pow(3,$m)
        $y=[math]::Pow(0.5,$m)
        if($x -gt $y){$s+=$choose*$x;$r+=$choose*$y}
        $choose*=($m-$j)/($j+1)
    }
    $low=$s*(1-$s)+$r*(1-$r)
    $high=$low+0.1*($s-$r)*($s-$r)
    Write-Host m $m $low $high
    if($m -le 16){Measure-RiskEvidence $low $high (16/$m)}
    Measure-RiskEvidence $low $high 16
}
```

## 14d VM 以旧记录选择是否继续

冻结 m=8、16 段、两候选风险。每期至少五对翻转指示一致才判共享。给定前后分类，每段更新不一致计数，超过 3 饱和为 4。最后按 14c 条件净收益是否为正决定是否开启 13v 的取样程序。试验程序只知道固定批次位置，所有数据只来自实付报价字节。用两条具有 3 与 4 次分类不一致的 1024 批历史在隔离 VM 中全程执行，边界处比较独立参考计数。用原生执行覆盖各类表与普通累加的高低价，测单位增量、外推整段成本；不把隔离历史计作原生。

## 14e 每段保留一位时如何少丢信息

只用每期八对的实付一致数量。按共享型、重抽型下两期计数联合概率，对每种计数组合计算 ε=0.1 相对 ε=0 的似然比。枚举似然比单阈值，把每段压成风险信号位，再对 16 段按同一经济目标更新。以 14d 两次硬分类为基线，检查相同记录数、相同位数下的免费历史期望增益。这里只比较单阈值家族，非全局最优声明。

```powershell
function Measure-RiskEvidence([double]$low,[double]$high,[int]$n){
    $a=3148.228492110646
    $b=-3942.4966572547933
    $gain=$mass=$on=0.0
    $logChoose=0.0
    $cut=-1
    foreach($j in 0..$n){
        $stable=[math]::Exp($logChoose+$j*[math]::Log($low)+($n-$j)*[math]::Log(1-$low))
        $fragile=[math]::Exp($logChoose+$j*[math]::Log($high)+($n-$j)*[math]::Log(1-$high))
        $post=0.1/(1+[math]::Exp($j*[math]::Log($low/$high)+($n-$j)*[math]::Log((1-$low)/(1-$high))))
        if([double]::IsNaN($post)){throw 'Undefined posterior'}
        if($j -eq 0){$min=$post}
        $mass+=($stable+$fragile)/2
        $v=($stable*$a+$fragile*$b)/2
        if($v -gt 0){$gain+=$v;$on+=($stable+$fragile)/2;$cut=$j}
        if($j -lt $n){$logChoose+=[math]::Log(($n-$j)/($j+1))}
    }
    if([math]::Abs($mass-1) -gt 1e-8 -or $gain -gt $a/2){throw 'Bounds'}
    [pscustomobject]@{gain=$gain;cut=$cut;on=$on;low=$low;high=$high}
}
$choose=1,8,28,56,70,56,28,8,1
$joint=foreach($i in 0..8){
    foreach($j in 0..8){
        $a=[math]::Pow(2,$i)/6561
        $b=[math]::Pow(2,$j)/6561
        $stable=($a*$b+1/65536)/2
        $switch=($a+$b)/512
        $ratio=0.9+0.1*$switch/$stable
        $w=$stable*$choose[$i]*$choose[$j]
        [pscustomobject]@{i=$i;j=$j;w=$w;alt=$w*$ratio;key=[math]::Round($ratio,12)}
    }
}
foreach($field in 'w','alt'){
    if([math]::Abs(($joint | Measure-Object $field -Sum).Sum-1) -gt 1e-10){throw 'Joint mass'}
}
$results=foreach($key in ($joint.key | Sort-Object -Unique)){
    $flag=@($joint | Where-Object key -ge $key)
    if($flag.Count -eq 81){continue}
    $row=Measure-RiskEvidence ($flag | Measure-Object w -Sum).Sum ($flag | Measure-Object alt -Sum).Sum 16
    $row | Add-Member -NotePropertyName threshold -NotePropertyValue $key -PassThru
}
$best=$results | Sort-Object gain -Descending | Select-Object -First 1
$best
foreach($i in 0..8){
    Write-Host $i (($joint | Where-Object i -eq $i | ForEach-Object {[int]($_.key -ge $best.threshold)}) -join '')
}
```

## 14f 保留完整计数的增益界

复用 14e 的两期计数模型，只为整套 13v 开或关决策估值。段对数似然逐项向下取整到 0.0001 网格，再向上补每段一个网格得到收益下界。利用 ε=0 下概率卷积，收益为 0.5×E₀[max(0,3148.22849−3942.49666 exp(总对数似然))]。比较 1、4、8、16 段，核对总质量和对 14e 的支配。这里的完整计数仍然只包含各市场对的翻转一致信息。

## 14g 在部署前重新采样

沿用 13v 一万次任务的候选策略，现允许在潜在切换之后、部署开始之前立即购买 0–4 对新样本，按每对 244 A 预算。假定采样期间类型固定且没有丢失部署机会。历史包括过去 16 段的分类差异 j，以及本次切换前 n 对连续一致的记录，两部分独立。旧类型为重抽的概率 p=1/(1+(4/3)^n)，新类型概率 r=p+(1−2p)E[ε|j]。比较直接启用 13t、放弃、续买至多四对。n=0、6、8、9、10、12、16，j=0、3、4、16。另查所有 j 是否存在只因旧经验可靠程度不同而改变初始动作的 n。

```powershell
function Get-Renewal([double]$r,[int]$limit,[double]$cost){
    $v=@{}
    for($i=$limit;$i -ge 0;$i--){
        foreach($s in 0..$i){
            $key=$i*10+$s
            $p=$r/($r+(1-$r)*[math]::Pow(2,$s)*[math]::Pow(2/3,$i))
            $net=117500*(1-$p)-77120000/90*$p
            $act=[int]($net -gt 0)
            $v[$key]=[math]::Max(0.0,$net)
            if($i -lt $limit){
                $match=2/3-$p/6
                $buy=$match*$v[($key+11)]+(1-$match)*$v[($key+10)]-$cost
                if($buy -gt $v[$key]){$v[$key]=$buy;$act=2}
            }
        }
    }
    [pscustomobject]@{action=$act;value=$v[0];immediate=$net}
}
foreach($n in 0..16){
    $old=1/(1+[math]::Pow(4/3,$n))
    $path=foreach($j in 0..16){
        $e=0.1/(1+[math]::Pow(0.42305796593485423/0.4373515944480599,$j)*[math]::Pow((1-0.42305796593485423)/(1-0.4373515944480599),(16-$j)))
        $r=$old+(1-2*$old)*$e
        $out=Get-Renewal $r 4 244
        if($n -in 0,6,8,9,10,12,16 -and $j -in 0,3,4,16){Write-Host $n $j $r $out.action $out.value $out.immediate}
        $out.action
    }
    Write-Host $n ($path -join '')
}
```

0 放弃，1 启用，2 购买新样本。

## 14h 旧经历如何影响重新采样的停止时刻

冻结 n=9。比较 j=0、8、16，按 14g 逆推并编译为 13k 的紧凑表，全部 16 种新一致次序使用相同输入对照。逐节点核对高低价格组合。选择两种历史造成行为差异的路径原生执行，如无差异保留负结果。独立计算含新样本费的条件净值；不向个体提供本次切换真值。

初步独立递推显示 n=9 三种 j 对所有输入都相同。保留该检验，再探索 n=0–16 的相同路径差异，作为下一轮选样依据。这里 j 是离线条件，不从 14d 已饱和的状态恢复计数。

## 14i 风险证据与实际收费联动

选择探索发现的 n=6，比较 j=0 与 j=1。旧记录在隔离 VM 中串行生成，最后一批原生核验；只区分零不一致和至少一次。再经过六对一致的旧市场对，若有任何不一致则退出这条条件路径。新市场先连续三次一致、再一次不一致。编译时按 244 A 报价，原生跑实际需要的三或四对，预期 j=0 三对后启用，j=1 四对后放弃。合并两套策略为同一个表，个体状态选路径。核对 j=1–16 的所有可达停止规则等价。再按实付增量检查差异是否仍存在。

## 14j 用真实报价核对差异

选择 n=15、j=0 与 3，按 202 A 规划。合并 j=0、1、≥2 的三个程序，只编译实际可达的节点。个体用同一状态连续处理 1024 批旧记录及 15 对一致的近期记录。每类最后一批历史和全部新样本原生执行，第一对一致，随后三对不一致。要求实付价格下两条路径的停止时刻和动作不变。检测 j=0–16 全部 16 种新路径与真实价格规划偏差，区分代表路径和所有路径。

复跑并核账。

```powershell
$env:RUST_MIN_STACK='16777216'
cargo test --offline --locked -p ocee-world-kernel --lib staleness:: -- --nocapture --test-threads=3 *> experiments/E001/local/B39-14j.log
$log='experiments/E001/local/B39-14j.log'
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
if($summary.Count -ne 78 -or ($summary | Measure-Object n -Sum).Sum -ne 1872){throw 'Missing batches'}
$summary | Sort-Object price,policy,rows,fee,n,path | Export-Csv experiments/E001/local/B39-14j.csv -NoTypeInformation -Encoding utf8
```

## 14k 把少见条件还原到总体

n=6、15，枚举近期所有一致计数与旧历史全部 17 种差异计数。以每对 204 A 统一参考价评估未来最多四对的选择价值。基线分别为不再购买、只参考近期记录购买、加入旧记录后购买、知道真实 ε 后购买。只给出离线决策上界，假定旧记录已经存在，不把 14j 条件执行程序当作完整覆盖所有 n 的程序。

用 14g 的 Get-Renewal 加下列代码。每组第一行给出全一致概率及该条件下旧记录的额外价值。第二行是 n、参考价、停止新增样本、按市场近期证据复查、旧记录额外价值、完美 ε 额外价值、全一致且 j≤1 的联合概率。

```powershell
$fee=204
function Get-BinomialMass([int]$n,[int]$j,[double]$p){
    $v=[math]::Pow($p,$j)*[math]::Pow(1-$p,$n-$j)
    for($i=1;$i -le $j;$i++){$v*=($n+1-$i)/$i}
    return $v
}
foreach($n in 6,15){
    $mass=$full=$fresh=$none=$perfect=$rare=0.0
    foreach($k in 0..$n){
        $a=Get-BinomialMass $n $k (2/3)
        $b=Get-BinomialMass $n $k 0.5
        $w=($a+$b)/2
        $old=$b/($a+$b)
        $r=$old+(1-2*$old)*0.05
        $flat=Get-Renewal $r 4 $fee
        $fresh+=$w*$flat.value
        $none+=$w*[math]::Max(0.0,$flat.immediate)
        foreach($e in 0,0.1){
            $perfect+=$w/2*(Get-Renewal ($old+(1-2*$old)*$e) 4 $fee).value
        }
        $conditional=0.0
        foreach($j in 0..16){
            $x=Get-BinomialMass 16 $j 0.42305796593485423
            $y=Get-BinomialMass 16 $j 0.4373515944480599
            $prob=($x+$y)/2
            $post=0.1*$y/($x+$y)
            $v=Get-Renewal ($old+(1-2*$old)*$post) 4 $fee
            $mass+=$w*$prob
            $conditional+=$prob*$v.value
            if($k -eq $n -and $j -le 1){$rare+=$w*$prob}
        }
        $full+=$w*$conditional
        if($k -eq $n){Write-Host $n $w ($conditional-$flat.value)}
    }
    if([math]::Abs($mass-1) -gt 1e-9 -or $full+1e-7 -lt $fresh -or $perfect+1e-7 -lt $full){throw 'Value bound'}
    Write-Host $n $fee $none $fresh ($full-$fresh) ($perfect-$fresh) $rare
}
```

## 14l 划分增益来源并计入近期采样开销

冻结 14k 的参考价，按近期配对数量 k 拆解旧记录的增量价值。再让 n 从 0 到 16，扣除所有 n 对近期样本相对无记忆试价的增量成本，找出哪一种固定样本量最合算。对照仅等到部署时买四对，以及不采样方案。旧记录仍视为已有。

复用 14k 脚本，将 n 循环设为 0..16，输出替换如下。

```powershell
        if($n -eq 15){Write-Host k $k $w ($w*($conditional-$flat.value))}
    Write-Host n $n ($fresh-$fee*$n) ($full-$fee*$n) ($perfect-$fee*$n)
```

## 14m 变化前后分配同一预算

延续 14l。16 对总上限，比较固定变化前买 n 对（0–16）和每次按新证据决定继续还是保留，变化后允许购买最多 4 对且总额不能超限。旧记录免费。每对 204 A。先按风险均值 5% 计算，再比较用 j 的后验及完美已知风险。前后两段都可以不买。切换时点外生，提前停止不改变切换概率或部署次数。检查旧记录与完美信息单调性、动态相对固定的收益差和预购数量。

在 14g 与 14k 的函数定义后执行。

```powershell
function Get-Allocation([double]$e,[double]$fee,[int]$budget){
    $v=@{};$spent=@{};$best=-1.0;$at=0
    for($n=$budget;$n -ge 0;$n--){
        $fixed=-$n*$fee
        foreach($k in 0..$n){
            $idx=32*$n+$k
            $a=Get-BinomialMass $n $k (2/3)
            $b=Get-BinomialMass $n $k 0.5
            $p=$b/($a+$b)
            $after=$p+(1-2*$p)*$e
            $out=Get-Renewal $after ([math]::Min(4,$budget-$n)) $fee
            $v[$idx]=$out.value
            $spent[$idx]=0.0
            $fixed+=($a+$b)/2*$out.value
            if($n -eq $budget){continue}
            $m=2/3-$p/6
            $more=$m*$v[($idx+33)]+(1-$m)*$v[($idx+32)]-$fee
            if($more -gt $v[$idx]){
                $v[$idx]=$more
                $spent[$idx]=1+$m*$spent[($idx+33)]+(1-$m)*$spent[($idx+32)]
            }
        }
        if($fixed -gt $best){$best=$fixed;$at=$n}
    }
    if($v[0]+1e-8 -lt $best -or $spent[0] -gt $budget){throw 'Allocation mismatch'}
    [pscustomobject]@{opt=$v[0];pairs=$spent[0];fixed=$best;at=$at}
}
$prior=Get-Allocation 0.05 204 16
$prior
$known=((Get-Allocation 0 204 16).opt+(Get-Allocation 0.1 204 16).opt)/2
$value=$bought=$fixed=0.0
foreach($j in 0..16){
    $x=Get-BinomialMass 16 $j 0.42305796593485423
    $y=Get-BinomialMass 16 $j 0.4373515944480599
    $r=Get-Allocation (0.1*$y/($x+$y)) 204 16
    $value+=($x+$y)/2*$r.opt
    $bought+=($x+$y)/2*$r.pairs
    $fixed+=($x+$y)/2*$r.fixed
}
if($value+1e-8 -lt $prior.opt -or $value -gt $known+1e-8){throw 'Information mismatch'}
Write-Host $value $bought $fixed $known
```

## 14n 同预算的原生两阶段停止

基线 14m。按 ε=0.05（无额外风险历史）预先求解，使用合并相同子树的紧凑程序，给定阶段切换机会，进入后段时等待实际时点。与预先固定样本数比较。先测量 204 A 规划的程序实际增量，再按实际价格求解并复核。检查同一套表内所有节点的 16 种输入组合；两种报价各跑一对原生，随后对有代表性的跨段路径进行原生验证。离线编译不计费。

报价迭代 204→236→235→235。按 235 A 运行三种原生输入，前期全部一致后复查全部不同、前期全部不同、前后均一致。三条路径各自完整重复，不共享历史。另按同价复算 14m 的预购数量和最优固定方案，属于同价反事实，未实测独立固定程序价格。

复现用 14j 命令改用 B39-14-all.log，核账目标 214 批、5136 单，输出 B39-14-all.csv。固定方案比较用 14m 的 Get-Allocation 0.05 235 16。

## 14o 停止规则的错估风险

冻结 14n 的实价程序，前向遍历所有可达的不同一致指示序列。分别给定前后两期各自的潜在类型，核对四种历史质量各为 1，分支费用、时点、行动及上限。混合到 5% 时必须与逆推值一致；再对照实际切换率 0、10%、20%、50% 及已知风险时重算的收益。均按固定 235 A 计费。

## 14p 直接复用已经支付的选择性历史

14n 每次取样都已经产生收据。把完成一次 14n 流程的终止路径用作下一轮的风险观测，不专门买 14d 的历史。两轮类型独立、ε 共享且仍取 0、0.1 等权。给定实际路径，使用两假设下从根到停止的完整概率，不按是否完成复查筛选。比较不记录、只记是否启用、只记复查对数、保存完整已付一致路径、完美了解 ε。用相同 235 A 价格离线重算下一轮价值，不计额外存储和重编译。验证未进入后段者不能更新风险、所有后验均值平均仍为 5%。

## 14q 多轮复用已付记录

先把 14p 的已停路径独立重复 1、4、16、64 轮，固定数据采集策略，最后再更新一次。比较完整停止记录、只记是否启用、只记复查次数，以及一位信号（路径似然更支持高风险）。假设风险固定，跨轮初始类型独立。以 ε=0 下的路径质量和风险 0.1 的对数似然比做卷积。用 14n 相同动作集和每对 235 A 的最优续期值作目标。复用收益按最后一轮计，历史采样的主任务收益不重复计入。

对数似然比按 0.00025 网格舍入，累积误差向外扩展至 0.002 网格。以低风险模型概率为权重积分。最优值减去固定动作的值在似然比上为凸函数，在 1 处为零，可用端点夹住每格的加权增益；浮点小于 1e−8 A 的差异忽略。

## 14r 同一字节中保留更多历史证据

旧程序终态只有 0、1 两种选择。保持继续状态编码不动，用其余未用字节为每种终止边分配不同编码，仍由预置表映射回是否启用。检验是否在不增加交易批次、返回长度、节点数的前提下保留更多可用证据。比较所有 1639 条路径的动作和输出、重新计算 64 轮价值，并在原生世界对照两类终止边的新旧价格。只测产生信号的成本，持久存储及跨轮推断需单列。
