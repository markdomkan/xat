# Checks that an installed Xat updates itself, without publishing anything. Run it after build.ps1 -Installer.
# It installs and removes Xat for the current user, so it only runs in CI or with -Force.
param(
    [ValidateSet("arm64", "x64")] [string] $Arch = "x64",
    [switch] $Force
)
$ErrorActionPreference = "Stop"
if (-not $env:CI -and -not $Force) { throw "this installs and removes Xat on this machine; use -Force to accept" }
Set-Location (Split-Path $PSScriptRoot -Parent)

$root = "$env:LOCALAPPDATA\Xat.Desktop"
$chats = "$env:APPDATA\xat\update-test.txt"
$next = "99.0.0"
$feed = "$PWD\dist\update-test"

function Installed-Version { ([xml](Get-Content "$root\current\sq.version" -Raw)).package.metadata.version }
function Wait-For([string] $what, [scriptblock] $check) {
    foreach ($i in 1..90) { if (& $check) { return }; Start-Sleep 1 }
    Get-ChildItem $root -Recurse -Filter *.log | ForEach-Object { Get-Content $_.FullName -Tail 60 }
    throw "timed out: $what"
}
function Stop-Xat { Get-Process Xat -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 2 }

Remove-Item $feed -Recurse -Force -ErrorAction SilentlyContinue
target\vpk\vpk.exe pack --packId Xat.Desktop --packTitle Xat --packAuthors Xat --packVersion $next `
    --packDir "dist\Xat-$Arch" --mainExe Xat.exe --channel "win-$Arch" --runtime "win-$Arch" --noInst --noPortable --outputDir $feed
if ($LASTEXITCODE) { throw "vpk pack failed" }

$setup = Get-ChildItem "dist\release-$Arch\*Setup.exe" | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList "--silent" -Wait
Stop-Xat
$first = Installed-Version
Write-Host "Installed $first"
if ($first -eq $next) { throw "the test needs an older version" }
New-Item -ItemType Directory -Force (Split-Path $chats) | Out-Null
Set-Content $chats "kept"

$env:XAT_UPDATE_FEED = $feed
Start-Process "$root\current\Xat.exe"
Wait-For "download of $next" { Test-Path "$root\packages\*$next*.nupkg" }
Start-Sleep 5
Stop-Xat
if ((Installed-Version) -ne $first) { throw "the update was installed before a restart" }

# The downloaded version installs the next time the app opens.
Start-Process "$root\current\Xat.exe"
Wait-For "install of $next" { (Test-Path "$root\current\sq.version") -and (Installed-Version) -eq $next }
Wait-For "app open after the update" { Get-Process Xat -ErrorAction SilentlyContinue }
if ((Get-Content $chats) -ne "kept") { throw "the data folder changed" }
Write-Host "Updated $first -> $(Installed-Version), data kept"

Stop-Xat
Start-Process "$root\Update.exe" -ArgumentList "uninstall", "--silent" -Wait
Remove-Item $chats
