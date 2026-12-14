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
