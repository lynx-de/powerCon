#!/bin/sh
# Draws powerCon's icon, a round meter with a consumption gauge and a bolt, into icon.png and icon.ico (needs ImageMagick).
set -eu
cd "$(dirname "$0")"

bolt='polygon 1140,540 640,1130 936,1130 890,1508 1408,918 1106,918'
gauge='fill none stroke-linecap round stroke-width 136'

# Drawn at 2048 px and scaled down once for smooth edges. Every shape is a mask (white on black) filled with a gradient.
magick -size 2048x2048 \
  \( xc:black -fill white -draw 'roundrectangle 0,0 2047,2047 460,460' -write mpr:tile +delete \) \
  \( xc:black -fill white -draw 'circle 1024,1024 1024,212' -write mpr:face +delete \) \
  \( xc:black -fill white -stroke white -strokewidth 64 -draw "stroke-linejoin round $bolt" -write mpr:bolt +delete \) \
  \( xc:black -stroke white -draw "$gauge ellipse 1024,1024 662,662 135,325" -write mpr:used +delete \) \
  \( -define gradient:angle=160 gradient:'#5b9dff-#1a45b8' \) \
  \( xc:'#0a1f5c' \( mpr:face -roll +0+56 -blur 0x48 -evaluate multiply 0.6 \) -alpha off -compose CopyOpacity -composite \) -compose over -composite \
  \( -define gradient:angle=180 gradient:'#ffffff-#dbe6f7' mpr:face -alpha off -compose CopyOpacity -composite \) -compose over -composite \
  -fill none -stroke '#c3d0e6' -draw "$gauge ellipse 1024,1024 662,662 135,405" -stroke none \
  \( -define gradient:angle=45 gradient:'#1d4ed8-#3b9bff' mpr:used -alpha off -compose CopyOpacity -composite \) -compose over -composite \
  \( xc:'#7a3b00' \( mpr:bolt -roll +0+30 -blur 0x24 -evaluate multiply 0.35 \) -alpha off -compose CopyOpacity -composite \) -compose over -composite \
  \( -define gradient:angle=180 gradient:'#ffb41f-#f56a00' mpr:bolt -alpha off -compose CopyOpacity -composite \) -compose over -composite \
  mpr:tile -alpha off -compose CopyOpacity -composite \
  -filter Lanczos -resize 512x512 -strip PNG32:icon.png
# At 16 px the gauge would only blur: that size gets a larger bolt on the plain dial.
magick \( icon.png -write mpr:icon +delete \) \
  \( mpr:icon -resize 256x256 \) \( mpr:icon -resize 128x128 \) \( mpr:icon -resize 64x64 \) \( mpr:icon -resize 48x48 \) \( mpr:icon -resize 32x32 \) \
  \( -size 2048x2048 xc:none -fill '#2f6be6' -draw 'roundrectangle 0,0 2047,2047 460,460' \
    -fill white -draw 'circle 1024,1024 1024,120' \
    -fill '#fb7a00' -draw 'polygon 1240,250 480,1150 930,1150 800,1800 1570,870 1110,870' -filter Box -resize 16x16 \) \
  icon.ico
