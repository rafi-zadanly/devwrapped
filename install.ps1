# Install the latest gitreel release on Windows.
#
#   irm https://raw.githubusercontent.com/rafi-zadanly/gitreel/main/install.ps1 | iex
#
# Set $env:GITREEL_INSTALL_DIR to choose the folder
# (default: %LOCALAPPDATA%\Programs\gitreel).
$ErrorActionPreference = 'Stop'

$repo = 'rafi-zadanly/gitreel'
$dir = if ($env:GITREEL_INSTALL_DIR) { $env:GITREEL_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\gitreel' }
$name = 'gitreel-x86_64-pc-windows-msvc'
$url = "https://github.com/$repo/releases/latest/download"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null

try {
    Write-Host "Downloading $name.zip..."
    Invoke-WebRequest "$url/$name.zip" -OutFile "$tmp\$name.zip" -UseBasicParsing
    Invoke-WebRequest "$url/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing

    $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match " $name\.zip$" }
    $expected = ($line -split ' ')[0]
    $actual = (Get-FileHash "$tmp\$name.zip" -Algorithm SHA256).Hash
    if (-not $expected -or $expected -ne $actual) { throw "checksum mismatch for $name.zip" }

    Expand-Archive "$tmp\$name.zip" -DestinationPath $tmp
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Copy-Item "$tmp\$name\gitreel.exe" $dir -Force
    Write-Host "Installed gitreel to $dir\gitreel.exe"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($userPath -split ';') -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', "$userPath;$dir", 'User')
        Write-Host "Added $dir to your PATH. Open a new terminal, then run: gitreel"
    } else {
        Write-Host 'Run: gitreel'
    }
} finally {
    Remove-Item -Recurse -Force $tmp
}
