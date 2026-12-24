param([switch]$VerifyOnly)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
$originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
$originalAppData = $env:LOCALAPPDATA
try {
    $pkg = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).packages[0]
    if ($LASTEXITCODE -or !$pkg.version) { throw 'Versi Cargo tidak tersedia.' }
    $icons = @{
        'IsengPDF.ico' = '42F880EC46C28ED2C4AB39F3706E9EC65BD177997CA090471B5B99384DF5A73E'
        'IsengPDF.png' = '34E28B021A29F96AFAC589D481DF5C365E1CF66F41A1D4793DFA7304EF4F0BB4'
    }
    foreach ($name in $icons.Keys) {
        if ((Get-FileHash "assets/$name").Hash -ne $icons[$name]) { throw 'Aset ikon berubah.' }
    }
    if (!$VerifyOnly) {
        cargo fmt --all --check
        if ($LASTEXITCODE) { throw 'Periksa format.' }
        $env:LOCALAPPDATA = "$PWD\target\test-profile"
        cargo test --locked
        if ($LASTEXITCODE) { throw 'Tes gagal.' }
        $env:LOCALAPPDATA = $originalAppData
        $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=/user"+[char]31+"--remap-path-prefix=$PWD=/project"
        cargo build --release --locked
        if ($LASTEXITCODE) { throw 'Build gagal.' }
    }
    $exe = Get-Item 'target/release/IsengPDF.exe'
    if ($exe.VersionInfo.ProductVersion -ne $pkg.version -or $exe.VersionInfo.FileVersion -ne $pkg.version) {
        throw 'Versi executable berbeda dari manifest.'
    }
    $bytes = [IO.File]::ReadAllBytes($exe.FullName)
    $terms = @($env:USERNAME,$env:COMPUTERNAME,$HOME,$PWD.Path,$originalAppData,'\Users\','/Users/')
    foreach ($encoding in @([Text.Encoding]::UTF8,[Text.Encoding]::Unicode)) {
        foreach ($offset in 0,1) {
            $content = $encoding.GetString($bytes,$offset,$bytes.Length-$offset)
            foreach ($term in $terms) {
                if ($term -and $content.IndexOf($term,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
                    throw 'Ada pengenal lokal dalam executable. Paket ditahan.'
                }
            }
        }
    }
    $out = "IsengPDF_Portable/v$($pkg.version)"
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    Copy-Item -LiteralPath $exe.FullName -Destination "$out/IsengPDF.exe"
    $archive = "IsengPDF_Portable/IsengPDF-v$($pkg.version)-windows-x64.zip"
    Compress-Archive -LiteralPath "$out/IsengPDF.exe" -DestinationPath $archive -Force
    Get-FileHash -LiteralPath $archive | Select-Object -ExpandProperty Hash
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags
    $env:LOCALAPPDATA = $originalAppData
    Pop-Location
}
