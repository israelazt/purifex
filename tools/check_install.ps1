# Does what the Fexarium CLI will do with a release zip, without changing the system:
# checks its .sha256, unpacks it into a temporary folder whose path has a space and an
# accent, runs the check of fexarium.json from there, looks at the kind of each program
# and removes the folder. It opens no window.
# Usage: powershell -File tools/check_install.ps1 [-Zip path]
#   -Zip  default: the zip in dist/ of the version of fexarium.json
param([string]$Zip)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent

if (-not $Zip) {
    $local = Get-Content (Join-Path $repo 'fexarium.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $asset = $local.targets.'windows-x86_64'.asset.Replace('{version}', $local.version)
    $Zip = Join-Path $repo "dist\$asset"
}
$Zip = (Resolve-Path $Zip).Path
$zipName = Split-Path $Zip -Leaf

$expected = "$((Get-FileHash $Zip -Algorithm SHA256).Hash.ToLowerInvariant())  $zipName"
$written = [IO.File]::ReadAllText("$Zip.sha256").TrimEnd("`n")
if ($written -cne $expected) { throw "the .sha256 says '$written' and the zip gives '$expected'" }
Write-Output "sha256  ok  $expected"

# 2: a window program, 3: a console one.
function Get-Subsystem([string]$path) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $pe = [BitConverter]::ToInt32($bytes, 0x3C)
    [BitConverter]::ToUInt16($bytes, $pe + 92)
}

# The script file stays ASCII: Windows PowerShell would misread an accent written here.
$base = Join-Path ([IO.Path]::GetTempPath()) ('purifex-check-' + [Guid]::NewGuid().ToString('N'))
$install = Join-Path $base "Prueba instalaci$([char]0x00F3)n"
New-Item -ItemType Directory -Force $install | Out-Null
try {
    Expand-Archive -Path $Zip -DestinationPath $install
    $manifest = Get-Content (Join-Path $install 'fexarium.json') -Raw -Encoding UTF8 | ConvertFrom-Json
    $entry = Join-Path $install $manifest.targets.'windows-x86_64'.entry
    $programs = @($manifest.commands | ForEach-Object { $_.path }) +
        @($manifest.shortcuts | ForEach-Object { $_.target })
    foreach ($program in $programs) {
        if (-not (Test-Path (Join-Path $install $program))) { throw "the zip lacks $program" }
    }
    Write-Output "unpacked  $((Get-ChildItem $install).Name -join ', ')"

    Set-Location $base
    $out = @(& $entry @($manifest.check.args))
    if ($LASTEXITCODE -ne 0) { throw "the check exited with $LASTEXITCODE" }
    $line = $out -join "`n"
    if ($line -cne "$($manifest.id) $($manifest.version)") {
        throw "the check wrote '$line' for version $($manifest.version)"
    }
    Write-Output "check  ok  $line"

    foreach ($command in $manifest.commands) {
        $kind = Get-Subsystem (Join-Path $install $command.path)
        if ($kind -ne 3) { throw "$($command.path) is a command and has subsystem $kind, not console" }
    }
    foreach ($shortcut in $manifest.shortcuts) {
        $kind = Get-Subsystem (Join-Path $install $shortcut.target)
        if ($kind -ne 2) { throw "$($shortcut.target) has a shortcut and subsystem $kind, not window" }
    }
    Write-Output 'kinds  ok  commands are console programs, shortcuts open without a console'
    Write-Output 'the package installs and answers'
} finally {
    Set-Location $repo
    Remove-Item -Recurse -Force $base
}
