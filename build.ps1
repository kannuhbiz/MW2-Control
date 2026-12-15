param([switch]$Test,[switch]$Small)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:DOTNET_CLI_HOME = Join-Path $PSScriptRoot '.dotnet'
    $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
    $env:DOTNET_NOLOGO = '1'
    $full = (!$Small).ToString().ToLowerInvariant()
    dotnet publish src\MW2Control.csproj -r win-x64 --configuration Release -o "$PSScriptRoot\dist" --self-contained $full -p:PublishSingleFile=true -p:DebugType=None -p:EnableCompressionInSingleFile=$full -p:IncludeNativeLibrariesForSelfExtract=$full --source https://api.nuget.org/v3/index.json
    if ($LASTEXITCODE) {throw 'Build failed'}
    if ($Test) {
        $work = Join-Path $PSScriptRoot 'test-output'
        [IO.Directory]::CreateDirectory($work) | Out-Null
        $result = Start-Process -FilePath "$PSScriptRoot\dist\MW2Control.exe" -WorkingDirectory $work -ArgumentList '--test' -PassThru -Wait -WindowStyle Hidden
        Get-Content -LiteralPath "$work\test-results.txt"
        if ($result.ExitCode) {throw 'Tests failed'}
    }
} finally {Pop-Location}
