# This test replaces an installation. Only run it on a disposable hosted VM.
$ErrorActionPreference = 'Stop'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Requires a GitHub-hosted Windows runner'
}
$key = 'HKCU:\Software\SXournal'
if (Test-Path $key) { throw 'Expected a clean user profile' }

function Invoke-TestMsi($operation, $file, $step) {
    $log = Join-Path $env:RUNNER_TEMP "$step.log"
    $arguments = @($operation, ('"{0}"' -f $file), '/qn', '/norestart', '/L*v', ('"{0}"' -f $log))
    $process = Start-Process msiexec.exe -ArgumentList $arguments -Wait -PassThru -WindowStyle Hidden
    if ($process.ExitCode -ne 0) {
        Select-String -Path $log -Pattern 'Return value 3' -Context 6,0
        throw "$step failed with MSI code $($process.ExitCode)"
    }
    Write-Host "$step succeeded"
}

$baseline = Join-Path $env:RUNNER_TEMP baseline.msi
Invoke-WebRequest 'https://github.com/samuelxs/SXournal/releases/download/v0.1.0/SXournal-0.1.0-x64.msi' -OutFile $baseline
if ((Get-FileHash $baseline).Hash -ne 'EEB73C210FB0E7796B1AE23F96A73973F794B078089D6F494835318ED8D65044') {
    throw 'Baseline MSI checksum mismatch'
}
$candidate = (Get-Item target/dist/*.msi).FullName
Invoke-TestMsi /i $baseline baseline
$settings = Join-Path $env:APPDATA 'SXournal\bindings.json'
$notebook = Join-Path $env:USERPROFILE 'Documents\sample.xoj'
foreach ($path in $settings, $notebook) {
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    Set-Content $path 'preservation check' -NoNewline
}
Invoke-TestMsi /i $candidate upgrade
$exe = Join-Path (Get-ItemPropertyValue -Path $key -Name InstallPath) 'SXournal.exe'
if ((Get-FileHash $exe).Hash -ne (Get-FileHash target/release/sxournal.exe).Hash) {
    throw 'Installed executable differs from release build'
}
foreach ($ext in '.pdf', '.xoj') {
    $names = (Get-Item "HKCU:\Software\Classes\$ext\OpenWithProgids").GetValueNames()
    if ($names -notcontains 'SXournal.Document') { throw "Missing Open with entry for $ext" }
}
Invoke-TestMsi /x $candidate uninstall
if (Test-Path $exe) { throw 'Uninstall left the executable behind' }
foreach ($path in $settings, $notebook) {
    if ((Get-Content $path -Raw) -ne 'preservation check') { throw "Lost user data in $path" }
}
