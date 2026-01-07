#!/bin/bash
# Convert SVG icons to PNG at different sizes
# Requires: ImageMagick or rsvg-convert

cd "$(dirname "$0")"

# Check which tool is available
if command -v convert &> /dev/null; then
    TOOL="imagemagick"
    echo "Using ImageMagick"
elif command -v rsvg-convert &> /dev/null; then
    TOOL="rsvg"
    echo "Using rsvg-convert"
else
    echo "Error: Neither ImageMagick (convert) nor rsvg-convert found"
    echo "Please install one of them:"
    echo "  macOS: brew install imagemagick"
    echo "  Ubuntu/Debian: sudo apt-get install librsvg2-bin"
    exit 1
fi

# Convert icons at different sizes
for state in default verified error; do
    for size in 16 32 48; do
        echo "Converting ${state}-${size}.png"

        if [ "$TOOL" == "imagemagick" ]; then
            convert -background none -resize ${size}x${size} icons/${state}.svg icons/${state}-${size}.png
        else
            rsvg-convert -w ${size} -h ${size} icons/${state}.svg -o icons/${state}-${size}.png
        fi
    done
done

echo "Icon conversion complete!"
