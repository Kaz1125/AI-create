<#
.SYNOPSIS
  コード署名証明書で taskbar-pulse.exe に署名し、検証します（ローカル実行用）。

  証明書は Windows の証明書ストア（CurrentUser\My）から探します。
  Certum の SimplySign（クラウド署名）を使う場合は、先に SimplySign Desktop を起動して
  ログインしておくと、証明書がストアに見える状態になります。

  自己署名証明書ではスマートアプリコントロールは通りません（信頼されたルート証明機関の
  証明書のみ考慮される）。出典:
  https://learn.microsoft.com/windows/apps/develop/smart-app-control/code-signing-for-smart-app-control

.EXAMPLE
  .\sign.ps1                                    # ストア内のコード署名証明書が1つならそれを使う
  .\sign.ps1 -Thumbprint 0123ABCD...            # 証明書を指定
  .\sign.ps1 -ExePath C:\Tools\taskbar-pulse.exe
#>
param(
    [string]$ExePath = (Join-Path $PSScriptRoot '..\target\release\taskbar-pulse.exe'),
    [string]$Thumbprint,
    [string]$TimestampUrl = 'http://time.certum.pl'
)
$ErrorActionPreference = 'Stop'

if (-not (Test-Path $ExePath)) { throw "exe が見つかりません: $ExePath  (先に cargo build --release)" }

# signtool.exe を Windows SDK から探す
$signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $signtool) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $signtool) { throw 'signtool.exe が見つかりません。Windows SDK (Visual Studio Build Tools の「Windows SDK」) を入れてください。' }

if (-not $Thumbprint) {
    $certs = @(Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object { $_.NotAfter -gt (Get-Date) })
    if ($certs.Count -eq 0) { throw '有効なコード署名証明書が見つかりません。' }
    if ($certs.Count -gt 1) {
        $certs | Format-Table Thumbprint, Subject, NotAfter -AutoSize
        throw '証明書が複数あります。-Thumbprint で指定してください。'
    }
    $Thumbprint = $certs[0].Thumbprint
}

Write-Host "署名します: $ExePath"
& $signtool sign /sha1 $Thumbprint /fd sha256 /tr $TimestampUrl /td sha256 /d 'Taskbar Pulse' $ExePath
if ($LASTEXITCODE -ne 0) { throw "signtool sign が失敗しました ($LASTEXITCODE)" }

& $signtool verify /pa /v $ExePath
if ($LASTEXITCODE -ne 0) { throw "signtool verify が失敗しました ($LASTEXITCODE)" }
Write-Host '署名と検証が完了しました。' -ForegroundColor Green
