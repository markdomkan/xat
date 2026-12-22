# Build the Windows app: Rust core -> C# bindings -> WinUI 3 app (-> optional installer and update package).
#   .\windows\build.ps1                 # native build for this machine (arm64 or x64)
#   .\windows\build.ps1 -Arch x64 -Installer
#   .\windows\build.ps1 -Jobs 0         # use every core (CI); the default 2 keeps the VM responsive
param(
    [ValidateSet("arm64", "x64")] [string] $Arch = $(if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "x64" }),
    [switch] $Installer,
    [int] $Jobs = 2
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$platform = if ($Arch -eq "arm64") { "ARM64" } else { "x64" }
# Cargo.toml has the only version number of the project; the macOS app reads it too.
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if (-not $version) { throw "no version in Cargo.toml" }

# Rust finds the MSVC linker and Windows SDK itself (via vswhere); no dev shell needed.

Write-Host "== Rust core ($target)"
rustup target add $target | Out-Null
$jobArgs = if ($Jobs -gt 0) { @("-j", $Jobs) } else { @() }
cargo build --release --lib --no-default-features --target $target @jobArgs
if ($LASTEXITCODE) { throw "cargo build failed" }
$dll = "target\$target\release\xat_core.dll"

Write-Host "== C# bindings"
if (-not (Get-Command uniffi-bindgen-cs -ErrorAction SilentlyContinue)) {
    # --locked: its newest allowed dependencies do not compile together.
    cargo install uniffi-bindgen-cs --locked --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag "v0.12.0+v0.32.0"
    if ($LASTEXITCODE) { throw "uniffi-bindgen-cs install failed" }
}
uniffi-bindgen-cs --library $dll --out-dir windows\Xat.ViewModels\Generated
if ($LASTEXITCODE) { throw "bindgen failed" }
New-Item -ItemType Directory -Force windows\Xat\native | Out-Null
Copy-Item $dll windows\Xat\native\ -Force

Write-Host "== WinUI app ($platform)"
$out = "dist\Xat-$Arch"
# The dotnet CLI ships without the PRI/MSIX tasks WinUI needs; borrow them from Visual Studio.
$extra = @()
$vsMsbuild = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
$appx = "$vsMsbuild\MSBuild\Microsoft\VisualStudio\v17.0\AppxPackage/"
if (Test-Path $appx) { $extra += "-p:AppxMSBuildToolsPath=$appx" }
dotnet publish windows\Xat\Xat.csproj -c Release -r "win-$Arch" -p:Platform=$platform -p:Version=$version -o $out @extra
if ($LASTEXITCODE) { throw "dotnet publish failed" }
Write-Host "Built $root\$out\Xat.exe"

if ($Installer) {
    Write-Host "== Installer and update package ($version)"
    # Same version as the Velopack package in Xat.csproj.
    dotnet tool update vpk --version 1.2.161 --tool-path target\vpk
    if ($LASTEXITCODE) { throw "could not install vpk" }
    # The id is also the install folder in %LocalAppData%. It is not "Xat" because crash.log lives there.
    target\vpk\vpk.exe pack --packId Xat.Desktop --packTitle Xat --packAuthors Xat --packVersion $version `
        --packDir $out --mainExe Xat.exe --icon windows\Xat\Xat.ico --channel "win-$Arch" --runtime "win-$Arch" `
        --shortcuts StartMenuRoot --outputDir "dist\release-$Arch"
    if ($LASTEXITCODE) { throw "vpk pack failed" }
}
