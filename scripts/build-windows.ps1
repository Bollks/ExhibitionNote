param(
  [ValidateSet("base")]
  [string]$Variant = "base"
)

$ErrorActionPreference = "Stop"
$workspace = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$runId = [Guid]::NewGuid().ToString()
$buildRoot = Join-Path $workspace "artifacts\builds\$runId\$Variant"
$frontend = Join-Path $buildRoot "frontend"
$target = Join-Path $buildRoot "target"
$configPath = Join-Path $buildRoot "tauri.release.json"
$inventoryPath = Join-Path $buildRoot "release-inventory.json"

New-Item -ItemType Directory -Path $frontend -Force | Out-Null
New-Item -ItemType Directory -Path $target -Force | Out-Null
$env:VITE_OUT_DIR = $frontend
$env:CARGO_TARGET_DIR = $target
$env:RUSTUP_HOME = "D:\DevTools\Rustup"
$env:CARGO_HOME = "D:\DevTools\Cargo"
$env:Path = "$env:CARGO_HOME\bin;$env:Path"

& pnpm build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$merge = @{
  build = @{
    beforeBuildCommand = ""
    frontendDist = $frontend
  }
  bundle = @{
    targets = @("nsis")
    useLocalToolsDir = $true
  }
}
[IO.File]::WriteAllText($configPath, ($merge | ConvertTo-Json -Depth 8), [Text.UTF8Encoding]::new($false))

& pnpm tauri build --target x86_64-pc-windows-msvc --bundles nsis --config $configPath
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$nsisDirectory = Join-Path $target "x86_64-pc-windows-msvc\release\bundle\nsis"
$installers = @(Get-ChildItem -LiteralPath $nsisDirectory -File -Filter "*.exe")
if ($installers.Count -ne 1) { throw "expected_exactly_one_nsis_installer" }

$inventory = @{
  schemaVersion = 1
  runId = $runId
  variant = $Variant
  buildRoot = $buildRoot
  frontendDist = $frontend
  moduleGraph = (Join-Path $frontend "module-graph.json")
  resourceInventory = (Join-Path $frontend "resource-inventory.json")
  cargoTargetDir = $target
  installerPath = $installers[0].FullName
  pnpmLock = (Join-Path $workspace "pnpm-lock.yaml")
  cargoLock = (Join-Path $workspace "src-tauri\Cargo.lock")
}
[IO.File]::WriteAllText($inventoryPath, ($inventory | ConvertTo-Json -Depth 8), [Text.UTF8Encoding]::new($false))
$pointer = @{ inventoryPath = $inventoryPath }
$pointerPath = Join-Path $workspace "artifacts\builds\current-base-inventory.json"
[IO.File]::WriteAllText($pointerPath, ($pointer | ConvertTo-Json), [Text.UTF8Encoding]::new($false))
Write-Output $inventoryPath
