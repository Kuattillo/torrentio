# Script de instalación de Torrentio (sin privilegios de administrador).
# Uso:  powershell -ExecutionPolicy Bypass -File install.ps1
#
# Copia el ejecutable a %LOCALAPPDATA%\Programs\Torrentio, crea el acceso directo
# en el menú Inicio y registra la entrada de desinstalación en "Aplicaciones".

$ErrorActionPreference = "Stop"

$source = Join-Path $PSScriptRoot "Torrentio.exe"
if (-not (Test-Path $source)) {
    # Si el script se ejecuta desde la raíz del paquete, el exe está al lado.
    $source = Join-Path (Split-Path $PSScriptRoot -Parent) "Torrentio.exe"
}
if (-not (Test-Path $source)) {
    Write-Error "No se encuentra Torrentio.exe junto a este script."
}

$appName = "Torrentio"
$destDir = Join-Path $env:LOCALAPPDATA "Programs\Torrentio"
$exe = Join-Path $destDir "Torrentio.exe"
$uninst = Join-Path $destDir "Uninstall.ps1"

New-Item -ItemType Directory -Force -Path $destDir | Out-Null
Copy-Item $source $exe -Force

# Copia también el desinstalador y la documentación si están presentes.
$extra = @("README.md", "LICENSE")
foreach ($f in $extra) {
    $p = Join-Path (Split-Path $source -Parent) $f
    if (Test-Path $p) { Copy-Item $p $destDir -Force }
}

# Acceso directo en el menú Inicio
$startMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$lnk = Join-Path $startMenu "$appName.lnk"
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut($lnk)
$sc.TargetPath = $exe
$sc.WorkingDirectory = $destDir
$sc.Description = "Cliente de escritorio para qBittorrent"
$sc.Save()

# Desinstalador
@"
`$appName = "$appName"
`$destDir = "$destDir"
Remove-Item (Join-Path `$env:APPDATA "Microsoft\Windows\Start Menu\Programs\`$appName.lnk") -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Torrentio" -Recurse -ErrorAction SilentlyContinue
`$borrar = Read-Host "¿Borrar también la configuración en %APPDATA%\Torrentio? (s/N)"
if (`$borrar -eq "s") { Remove-Item (Join-Path `$env:APPDATA "Torrentio") -Recurse -Force -ErrorAction SilentlyContinue }
Remove-Item `$destDir -Recurse -Force -ErrorAction SilentlyContinue
Read-Host "Torrentio desinstalado. Pulsa Enter para cerrar"
"@ | Set-Content -Path $uninst -Encoding UTF8

# Entrada en Aplicaciones / Programas y características
$reg = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Torrentio"
New-Item -Path $reg -Force | Out-Null
$sizeKb = [math]::Round((Get-Item $exe).Length / 1KB)
Set-ItemProperty -Path $reg -Name "DisplayName" -Value $appName
Set-ItemProperty -Path $reg -Name "DisplayVersion" -Value "0.7.1"
Set-ItemProperty -Path $reg -Name "Publisher" -Value "Carlos"
Set-ItemProperty -Path $reg -Name "DisplayIcon" -Value $exe
Set-ItemProperty -Path $reg -Name "InstallLocation" -Value $destDir
Set-ItemProperty -Path $reg -Name "EstimatedSize" -Value $sizeKb -Type DWord
Set-ItemProperty -Path $reg -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $reg -Name "NoRepair" -Value 1 -Type DWord
Set-ItemProperty -Path $reg -Name "UninstallString" -Value "powershell -ExecutionPolicy Bypass -File `"$uninst`""

Write-Host ""
Write-Host "Torrentio instalado en: $destDir" -ForegroundColor Green
Write-Host "Acceso directo creado en el menú Inicio."
$run = Read-Host "¿Ejecutar ahora? (s/N)"
if ($run -eq "s") { Start-Process $exe }
