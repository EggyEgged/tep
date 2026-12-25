param([Parameter(Mandatory=$true)][string]$Prefix)
$ErrorActionPreference = 'Stop'
$previous = $env:TEP_HOME
$env:TEP_HOME = [IO.Path]::GetFullPath($Prefix)
$tep = Join-Path $PSScriptRoot 'tep.exe'
function Invoke-TepInstallerStep {
    & $tep @args
    if ($LASTEXITCODE -ne 0) { throw "tep step failed ($LASTEXITCODE)" }
}
try {
    $version = (Invoke-TepInstallerStep version) -replace '^tep ', ''
    Invoke-TepInstallerStep toolchain install $version --from $tep
    Invoke-TepInstallerStep component add docs --from (Join-Path $PSScriptRoot 'handbook')
    Invoke-TepInstallerStep component add playground --from (Join-Path $PSScriptRoot 'playground')
    Invoke-TepInstallerStep component add vscode --from (Join-Path $PSScriptRoot 'tep.vsix')
    Invoke-TepInstallerStep toolchain verify
    Write-Output "Run $env:TEP_HOME\bin\tep.exe doctor to verify native tools."
} finally {
    $env:TEP_HOME = $previous
}
