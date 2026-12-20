# Chronos App Icons

Generate required icon formats from `icon.svg`:

## Required formats:
- `32x32.png` (32x32)
- `128x128.png` (128x128)
- `128x128@2x.png` (256x256)
- `icon.icns` (macOS)
- `icon.ico` (Windows)

## Quick generation (requires ImageMagick):
```bash
# PNG sizes
magick icon.svg -resize 32x32 32x32.png
magick icon.svg -resize 128x128 128x128.png
magick icon.svg -resize 256x256 128x128@2x.png

# ICO (Windows)
magick icon.svg -define icon:auto-resize=256,128,64,48,32,16 icon.ico

# ICNS (macOS) - requires iconutil
mkdir -p icon.iconset
magick icon.svg -resize 16x16 icon.iconset/icon_16x16.png
magick icon.svg -resize 32x32 icon.iconset/icon_16x16@2x.png
magick icon.svg -resize 32x32 icon.iconset/icon_32x32.png
magick icon.svg -resize 64x64 icon.iconset/icon_32x32@2x.png
magick icon.svg -resize 128x128 icon.iconset/icon_128x128.png
magick icon.svg -resize 256x256 icon.iconset/icon_128x128@2x.png
magick icon.svg -resize 256x256 icon.iconset/icon_256x256.png
magick icon.svg -resize 512x512 icon.iconset/icon_256x256@2x.png
magick icon.svg -resize 512x512 icon.iconset/icon_512x512.png
magick icon.svg -resize 1024x1024 icon.iconset/icon_512x512@2x.png
iconutil -c icns icon.iconset
```

## Alternative: Online tools
- https://iconverticons.com/online/
- https://cloudconvert.com/svg-to-ico
- https://cloudconvert.com/svg-to-icns

## Placeholder files
The build will fail without proper icons. Generate them before building for release.