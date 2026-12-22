# Generates the C# bindings from a compiled core. It works on any system, so the tests do not need Windows.
#   ./windows/bindings.ps1 -Library target/debug/libxat_core.so
param([Parameter(Mandatory)] [string] $Library)
$ErrorActionPreference = "Stop"

if (-not (Get-Command uniffi-bindgen-cs -ErrorAction SilentlyContinue)) {
    # --locked: its newest allowed dependencies do not compile together.
    cargo install uniffi-bindgen-cs --locked --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag "v0.12.0+v0.32.0"
    if ($LASTEXITCODE) { throw "uniffi-bindgen-cs install failed" }
}
uniffi-bindgen-cs --library $Library --out-dir "$PSScriptRoot/Xat.ViewModels/Generated"
if ($LASTEXITCODE) { throw "bindgen failed" }
