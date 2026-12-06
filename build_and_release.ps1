$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

flutter build windows --release --verbose

if ($LASTEXITCODE -ne 0) {
    throw "Flutter build failed ($LASTEXITCODE)"
}

& "$env:ProgramFiles\Inno Setup 7\ISCC.exe" setup.iss

if ($LASTEXITCODE -ne 0) {
    throw "Failed Inno Setup Compiler ($LASTEXITCODE)"
}
