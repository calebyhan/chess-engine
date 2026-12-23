# Downloads what training needs into the git-ignored tools folder: the bullet
# trainer's data utilities and three CUDA libraries. Nothing is installed.
# By running this you accept NVIDIA's CUDA licence:
# https://docs.nvidia.com/cuda/eula/index.html
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$tools = Join-Path $root 'tools'
$cuda = Join-Path $tools 'cuda'
$downloads = Join-Path $tools 'downloads'
New-Item -ItemType Directory -Force $cuda, $downloads | Out-Null

$base = 'https://developer.download.nvidia.com/compute/cuda/redist'
$parts = @(
    @('cuda_cudart/windows-x86_64/cuda_cudart-windows-x86_64-13.3.29-archive.zip',
        '1feb7dd266813ffe8dbc24e115183a5ac35a4795c8d34aca0df85ab616b64d9c'),
    @('cuda_nvrtc/windows-x86_64/cuda_nvrtc-windows-x86_64-13.3.33-archive.zip',
        '8519f678588610bf380ccaac130729aa1a624c407183e7ad9c319c19ecc63d2f'),
    @('libcublas/windows-x86_64/libcublas-windows-x86_64-13.5.1.27-archive.zip',
        'c946e1c825e05895747a95ed4fee18030b08052c09783b9b7b19818fd2e31f58')
)
foreach ($part in $parts) {
    $file = Join-Path $downloads (Split-Path -Leaf $part[0])
    if (-not (Test-Path $file)) { curl.exe -sSfL -o $file "$base/$($part[0])" }
    if ((Get-FileHash $file).Hash -ne $part[1]) { throw "$file has the wrong checksum." }
    & "$env:SystemRoot\System32\tar.exe" -xf $file -C $cuda --strip-components=1
    if ($LASTEXITCODE) { throw "Could not unpack $file." }
}

$bullet = Join-Path $tools 'bullet'
if (-not (Test-Path $bullet)) { git clone -q https://github.com/jw1912/bullet $bullet }
git -C $bullet checkout -q d8a6bee2654fa47c2ac826a5562d72287d703016
if ($LASTEXITCODE) { throw 'Could not get the pinned version of bullet.' }
cargo build --release --manifest-path "$bullet\Cargo.toml" --package bullet-utils --target-dir "$root\target\bullet-utils"
if ($LASTEXITCODE) { throw 'Could not build bullet-utils.' }
'Ready to train.'
