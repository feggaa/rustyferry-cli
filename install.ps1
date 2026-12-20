& {
    $ErrorActionPreference = 'Stop'
    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    $target = switch ($arch) {
        'AMD64' { 'x86_64' }
        'ARM64' { 'aarch64' }
        default { throw "No Windows binary for $arch. See Install from source in the README." }
    }

    $repo = 'feggaa/rustyferry-cli'
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases/latest"
    $tag = $release.tag_name
    if ($tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Unexpected release tag' }
    $name = "rustyferry-cli-$($tag.Substring(1))-windows-$target.zip"
    $asset = $release.assets | Where-Object { $_.name -ceq $name }
    if (!$asset) { throw "No release archive named $name" }
    if ([string]$asset.digest -notmatch '^sha256:[a-f0-9]{64}$') { throw 'Missing or invalid GitHub SHA-256 digest' }

    $root = Join-Path $env:LOCALAPPDATA 'RustyFerryCLI'
    $bin = Join-Path $root 'bin'
    $tmp = Join-Path $root ('.install-' + [guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $bin, $tmp -Force | Out-Null
    try {
        Write-Host "Downloading Ferry $tag for Windows $target..."
        $zip = Join-Path $tmp $name
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/$repo/releases/download/$tag/$name" -OutFile $zip
        $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
        if ("sha256:$hash" -ne $asset.digest) { throw 'SHA-256 mismatch; installation stopped' }
        Expand-Archive -LiteralPath $zip -DestinationPath $tmp
        foreach ($file in 'LICENSE', 'THIRD_PARTY_NOTICES') {
            Move-Item -LiteralPath (Join-Path $tmp $file) -Destination $root -Force
        }
        Move-Item -LiteralPath (Join-Path $tmp 'ferry.exe') -Destination $bin -Force
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force
    }

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($userPath -split ';') -notcontains $bin) {
        $newPath = if ($userPath) { "$bin;$userPath" } else { $bin }
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    }
    if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
    Write-Host "Installed Ferry $tag in $bin. Get started: ferry --help"
}
