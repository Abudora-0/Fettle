# Renders assets/installer/*.html with Edge into the 24 bit BMPs the NSIS installer uses.
# Run again after changing the HTML: powershell -File scripts/installer-art.ps1
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$dir = Join-Path (Split-Path $PSScriptRoot) "assets\installer"
$profile = Join-Path $env:TEMP "fettle-art"

foreach ($page in @(@{ name = "sidebar"; w = 164; h = 314 }, @{ name = "header"; w = 150; h = 57 })) {
  $png = Join-Path $env:TEMP "fettle-$($page.name).png"
  $url = ([Uri](Join-Path $dir "$($page.name).html")).AbsoluteUri
  # Headless Edge enforces a minimum window width, so render large and crop.
  & $edge --headless=new --disable-gpu --hide-scrollbars --disable-lcd-text --force-device-scale-factor=1 --allow-file-access-from-files `
    "--user-data-dir=$profile" "--window-size=600,500" "--screenshot=$png" $url | Out-Null
  for ($i = 0; $i -lt 100 -and -not (Test-Path $png); $i++) { Start-Sleep -Milliseconds 100 }
  $shot = [System.Drawing.Image]::FromFile($png)
  $bmp = New-Object System.Drawing.Bitmap $page.w, $page.h, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $rect = New-Object System.Drawing.Rectangle 0, 0, $page.w, $page.h
  $g.DrawImage($shot, $rect, $rect, [System.Drawing.GraphicsUnit]::Pixel)
  $bmp.Save((Join-Path $dir "$($page.name).bmp"), [System.Drawing.Imaging.ImageFormat]::Bmp)
  $g.Dispose(); $bmp.Dispose(); $shot.Dispose()
  Remove-Item $png
}
Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
"wrote $dir\sidebar.bmp and header.bmp"
