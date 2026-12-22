$ErrorActionPreference = 'Stop'
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'dusk_desktop').version
if (!$version -or ($env:GITHUB_REF -like 'refs/tags/*' -and $env:GITHUB_REF_NAME -ne "v$version")) {
    throw 'Missing version or mismatched release tag'
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$bundle = Join-Path $stage Duskcode
New-Item -ItemType Directory -Path $bundle | Out-Null
try {
    Copy-Item (Join-Path $metadata.target_directory 'x86_64-pc-windows-msvc/release/duskcode-gui.exe') "$bundle/Duskcode.exe"
    Copy-Item resources "$bundle/resources" -Recurse -Force
    Set-Content "$bundle/resources/VERSION" $version -Encoding utf8NoBOM
    @'
Extract the whole ZIP and start Duskcode.exe. Keep resources next to it.
Install Git for Windows to enable Git and shell commands for the agent.
The built-in terminal uses PowerShell. Separate plugin windows are unavailable.
To update, extract a newer release into a new folder.
'@ | Set-Content "$bundle/README.txt" -Encoding utf8NoBOM
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    $archive = Join-Path $PWD "dist/Duskcode-$version-windows-amd64.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($bundle, $archive)
    Expand-Archive $archive "$stage/Extracted app"
    $check = Start-Process "$stage/Extracted app/Duskcode.exe" -ArgumentList '--check-install' -PassThru
    if (!$check.WaitForExit(30000)) { $check.Kill(); throw 'Startup check timed out' }
    if ($check.ExitCode -ne 0) { throw "Startup check failed ($($check.ExitCode))" }
} finally {
    Remove-Item $stage -Recurse -Force
}
