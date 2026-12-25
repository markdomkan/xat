# Leaves in target\vulkan what Whisper needs to use the graphics card of any brand on Windows x64:
#   sdk\            compiles its Vulkan code
#   vulkan-1.dll    finds the drivers of the card; it goes with the app, because without it Xat would not even
#                   open on a PC that has no Vulkan
$ErrorActionPreference = "Stop"
# With 1.4.370.0, glslc cannot compile some shaders of the whisper.cpp that Xat uses.
$version = "1.4.313.0"
$folder = "$(Split-Path $PSScriptRoot -Parent)\target\vulkan"
if (Test-Path "$folder\$version") { return }

if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
New-Item -ItemType Directory $folder | Out-Null
$downloads = "https://sdk.lunarg.com/sdk/download/$version/windows"
# Its progress bar makes a download many times slower in PowerShell 5.
$ProgressPreference = "SilentlyContinue"
Invoke-WebRequest "$downloads/vulkan_sdk.exe" -OutFile "$folder\sdk.exe" -UseBasicParsing
Invoke-WebRequest "$downloads/vulkan-runtime-components.zip" -OutFile "$folder\runtime.zip" -UseBasicParsing

# copy_only: it changes nothing else on this machine.
$install = "--root", "$folder\sdk", "--accept-licenses", "--default-answer", "--confirm-command", "install", "copy_only=1"
$installer = Start-Process "$folder\sdk.exe" $install -Wait -PassThru
if ($installer.ExitCode) { throw "could not install the Vulkan SDK" }
Expand-Archive "$folder\runtime.zip" "$folder\runtime"
Copy-Item "$folder\runtime\*\x64\vulkan-1.dll" $folder
Remove-Item "$folder\sdk.exe", "$folder\runtime.zip", "$folder\runtime" -Recurse
# Only a complete download gets this mark.
New-Item "$folder\$version" | Out-Null
