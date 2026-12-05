# Installs a copy of Purifex to use day to day (docs/BETTER_THAN_REVO_PLAN.md, U.1): the one
# in target\release is rewritten by every build, and a build fails while it is open.
#   powershell -ExecutionPolicy Bypass -File tools/install.ps1            builds and installs
#   powershell -ExecutionPolicy Bypass -File tools/install.ps1 -Remove    removes the copy
# One file and one shortcut in the Start menu: no administrator and no uninstaller. What
# Purifex keeps (quarantine, scans, history) in %LOCALAPPDATA%\Fexarium\Purifex, or in
# %LOCALAPPDATA%\Purifex if it was there before, is never touched. To share it, Fexarium
# installs the releases (fexarium.json); this script is for the copy built here.
param([switch]$Remove)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

$folder = Join-Path $env:LOCALAPPDATA 'Programs\Purifex'
$exe = Join-Path $folder 'purifex.exe'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Purifex.lnk'

# Windows does not let an open program be replaced or deleted. It is never killed: it may
# be in the middle of an uninstall, or be the MCP server of an AI client.
function Stop-IfOpen {
    $open = @(Get-Process -Name purifex -ErrorAction SilentlyContinue)
    # The path of a process started as an administrator cannot be read: it counts too.
    $open = @($open | Where-Object { -not $_.Path -or $_.Path -eq $exe })
    if ($open.Count -eq 0) { return }
    $names = ($open | ForEach-Object { "$($_.ProcessName).exe (proceso $($_.Id))" }) -join ', '
    Write-Host "Purifex está abierto: $names."
    Write-Host 'Cierra su ventana y el cliente de IA que use su servidor MCP, y vuelve a ejecutarlo.'
    Write-Host 'No se ha cambiado nada.'
    exit 1
}

if ($Remove) {
    Stop-IfOpen
    if (Test-Path $exe) { Remove-Item $exe }
    # Only if empty: nothing that this script did not put there is deleted.
    if ((Test-Path $folder) -and -not (Get-ChildItem $folder -Force)) { Remove-Item $folder }
    if (Test-Path $shortcut) { Remove-Item $shortcut }
    Write-Host 'Quitados el programa y el acceso directo de Purifex.'
    $data = Join-Path $env:LOCALAPPDATA 'Fexarium\Purifex'
    if (-not (Test-Path $data)) { $data = Join-Path $env:LOCALAPPDATA 'Purifex' }
    Write-Host "Sus datos siguen en $data."
    Write-Host 'Si lo añadiste a tu cliente de IA: claude mcp remove --scope user purifex'
    exit 0
}

cargo build --release -p purifex
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Stop-IfOpen
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item 'target\release\purifex.exe' $exe -Force

$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
$link.TargetPath = $exe
$link.Arguments = 'ui'
$link.WorkingDirectory = $folder
$link.Description = 'Purifex'
$link.Save()

Write-Host ''
Write-Host "Instalado en $exe"
Write-Host 'Ábrelo desde el menú Inicio: Purifex.'
Write-Host 'Para tu IA (MCP, solo lectura del disco):'
Write-Host "  claude mcp add --scope user purifex -- `"$exe`" mcp"
