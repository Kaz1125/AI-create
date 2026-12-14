<#
.SYNOPSIS
  Taskbar Pulse がスマートアプリコントロール (SAC) にブロックされているかを確認します。
  管理者権限は不要です（イベントログの一部は管理者でないと読めない場合があります）。

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\check-sac.ps1 -ExePath C:\Tools\taskbar-pulse.exe
#>
param(
    [string]$ExePath = (Join-Path $PSScriptRoot '..\target\release\taskbar-pulse.exe'),
    [int]$Days = 7
)

Write-Host '=== 1. スマートアプリコントロールの状態 ===' -ForegroundColor Cyan
# 0 = オフ, 1 = オン(強制), 2 = 評価モード
# 出典: https://learn.microsoft.com/windows/apps/develop/smart-app-control/test-your-app-with-smart-app-control
$state = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -Name VerifiedAndReputablePolicyState -ErrorAction SilentlyContinue).VerifiedAndReputablePolicyState
switch ($state) {
    0 { Write-Host 'オフ (0)' }
    1 { Write-Host 'オン / 強制モード (1)  ← ブロックが発生するモード' -ForegroundColor Yellow }
    2 { Write-Host '評価モード (2)  ← ブロックはしない' }
    default { Write-Host "不明 ($state)" }
}

Write-Host "`n=== 2. exe の署名 ===" -ForegroundColor Cyan
if (Test-Path $ExePath) {
    $sig = Get-AuthenticodeSignature -FilePath $ExePath
    Write-Host ("ファイル : {0}" -f (Resolve-Path $ExePath))
    Write-Host ("状態     : {0}" -f $sig.Status)   # NotSigned / Valid / UnknownError など
    if ($sig.SignerCertificate) {
        Write-Host ("署名者   : {0}" -f $sig.SignerCertificate.Subject)
        Write-Host ("発行元   : {0}" -f $sig.SignerCertificate.Issuer)
    }
    Write-Host ("SHA256   : {0}" -f (Get-FileHash $ExePath -Algorithm SHA256).Hash)
} else {
    Write-Host "exe が見つかりません: $ExePath  (-ExePath で指定してください)" -ForegroundColor Red
}

Write-Host "`n=== 3. CodeIntegrity のブロック記録 (直近 $Days 日, taskbar-pulse 関連) ===" -ForegroundColor Cyan
# 3077 = 強制モードでブロック, 3076 = 監査(評価)モード, 3089 = 署名情報, 3033 = 署名要件を満たさずロード拒否
try {
    $events = Get-WinEvent -FilterHashtable @{
        LogName   = 'Microsoft-Windows-CodeIntegrity/Operational'
        Id        = 3033, 3076, 3077, 3089
        StartTime = (Get-Date).AddDays(-$Days)
    } -ErrorAction Stop | Where-Object { $_.Message -match 'taskbar-pulse' }
    if ($events) {
        $events | Select-Object -First 20 TimeCreated, Id, @{n='Message';e={($_.Message -split "`n")[0]}} | Format-Table -AutoSize -Wrap
        Write-Host '3077 があれば SAC (App Control) によるブロックです。' -ForegroundColor Yellow
    } else {
        Write-Host '該当するイベントはありません（SAC 以外の原因の可能性、または期間外）。'
    }
} catch {
    Write-Host "イベントログを読めませんでした: $($_.Exception.Message)" -ForegroundColor Red
}
