# Run with WiX 3.14.1 binaries extracted to target\wix, or pass -Wix.
param([string]$Wix="target\wix",[ValidateSet("debug","release")]$Profile="debug")
$ErrorActionPreference="Stop"
Push-Location (Join-Path $PSScriptRoot "..")
try {
    $version=(Get-Content Cargo.toml | Select-String '^version = "([0-9.]+)"').Matches[0].Groups[1].Value
    $out="target\dist\SXournal-$version-x64.msi"
    $binary="target\$Profile\sxournal.exe"
    New-Item -ItemType Directory -Force target\dist | Out-Null
    & "$Wix\candle.exe" -nologo -arch x64 "-dVersion=$version" "-dBinary=$binary" -out target\SXournal.wixobj packaging\SXournal.wxs
    if ($LASTEXITCODE) { throw "MSI compilation failed" }
    & "$Wix\light.exe" -nologo -spdb -ext "$Wix\WixUIExtension.dll" -ext "$Wix\WixUtilExtension.dll" -out $out target\SXournal.wixobj
    if ($LASTEXITCODE) { throw "MSI linking failed" }
    Get-FileHash $out
} finally { Pop-Location }
