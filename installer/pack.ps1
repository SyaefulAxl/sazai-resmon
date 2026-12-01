param(
    [Parameter(Mandatory)][string]$OutputDir,
    [Parameter(Mandatory)][string]$Compiler,
    [string]$Executable = (Join-Path $PSScriptRoot '..\ResourceMonitoring.exe')
)

$ErrorActionPreference = 'Stop'
$OutputDir = [IO.Path]::GetFullPath($OutputDir)
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$Compiler = (Resolve-Path -LiteralPath $Compiler).Path
$version = (Get-Item -LiteralPath $Executable).VersionInfo.ProductVersion.Trim()
if ($version -ne '2.0.0') { throw "Unexpected Windows executable version: $version" }

New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
$setup = Join-Path $OutputDir 'ResourceMonitoring-Setup.exe'
$zip = Join-Path $OutputDir 'ResourceMonitoring-Portable.zip'
if ((Test-Path -LiteralPath $setup) -or (Test-Path -LiteralPath $zip)) {
    throw "Package files already exist in $OutputDir; choose an empty output folder."
}

& $Compiler "/O$OutputDir" "/DBuildExe=$Executable" (Join-Path $PSScriptRoot 'setup.iss')
if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw 'Inno Setup failed' }

$dlls = Get-ChildItem -File (Join-Path $PSScriptRoot '..\*.dll') | Select-Object -ExpandProperty FullName
Compress-Archive -LiteralPath (@($Executable) + @($dlls)) -DestinationPath $zip -CompressionLevel Optimal

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $entry = $archive.GetEntry('ResourceMonitoring.exe')
    if (!$entry) { throw 'The portable archive does not contain ResourceMonitoring.exe.' }
    $stream = $entry.Open()
    try { $portableHash = (Get-FileHash -InputStream $stream).Hash }
    finally { $stream.Dispose() }
    if ($portableHash -ne (Get-FileHash -LiteralPath $Executable).Hash) {
        throw 'The portable executable differs from the installer input.'
    }
}
finally { $archive.Dispose() }
Get-FileHash -LiteralPath $setup,$zip -Algorithm SHA256 | Format-Table
