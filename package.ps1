$ErrorActionPreference='Stop'
$exe=Get-Item "$PSScriptRoot/src-tauri/target/release/puresurvive.exe"
if ($exe.LastWriteTime -lt (Get-Item "$PSScriptRoot/dist/index.html").LastWriteTime) { throw 'Rebuild the desktop binary after the frontend.' }
$dir=New-Item -ItemType Directory -Force "$PSScriptRoot/release"
Copy-Item $exe.FullName "$dir/PureSurvive.exe" -Force
$loader="$PSScriptRoot/src-tauri/target/release/WebView2Loader.dll"
if (-not (Test-Path -LiteralPath $loader -PathType Leaf)) {
    $built="$PSScriptRoot/src-tauri/target/release/build/webview2-com-sys"
    $candidate=Get-ChildItem -LiteralPath $built -Recurse -File -Filter 'WebView2Loader.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\out\\x64\\WebView2Loader\.dll$' } |
        Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    if (-not $candidate) { throw '缺少 x64 WebView2Loader.dll，请先完成 Tauri release 构建' }
    Copy-Item -LiteralPath $candidate.FullName -Destination $loader -Force
}
Copy-Item -LiteralPath $loader -Destination "$dir/WebView2Loader.dll" -Force
$guard="$PSScriptRoot/src-tauri/esov1-guard"
if (-not (Test-Path -LiteralPath "$guard/Eso.Studio.exe" -PathType Leaf)) { throw '缺少 ESOV1 2.0 Guard 运行时' }
if (Test-Path -LiteralPath "$dir/esov1") { Remove-Item -LiteralPath "$dir/esov1" -Recurse -Force }
New-Item -ItemType Directory -Force "$dir/esov1" | Out-Null
Copy-Item -LiteralPath $guard -Destination "$dir/esov1/guard" -Recurse -Force
Compress-Archive -Path "$dir/PureSurvive.exe","$dir/WebView2Loader.dll","$dir/minecraft-launcher-lib-LICENSE.txt","$dir/esov1" -DestinationPath "$PSScriptRoot/PureSurvive-Windows-x64.zip" -Force
