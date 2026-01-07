#!/usr/bin/env python3
"""
Generate simple PNG icons for the Firefox extension.
Requires: pip install pillow
"""

from PIL import Image, ImageDraw, ImageFont
import os

def create_icon(size, text, bg_color, text_color, filename):
    """Create a simple icon with text"""
    img = Image.new('RGB', (size, size), bg_color)
    draw = ImageDraw.Draw(img)

    # Try to use a decent font size
    font_size = int(size * 0.7)

    try:
        # Try to use system font
        font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", font_size)
    except:
        try:
            font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", font_size)
        except:
            # Fall back to default font
            font = ImageFont.load_default()

    # Get text bounding box
    bbox = draw.textbbox((0, 0), text, font=font)
    text_width = bbox[2] - bbox[0]
    text_height = bbox[3] - bbox[1]

    # Center the text
    x = (size - text_width) / 2
    y = (size - text_height) / 2 - bbox[1]

    draw.text((x, y), text, fill=text_color, font=font)

    img.save(filename)
    print(f"Created {filename}")

def main():
    # Create icons directory
    os.makedirs("icons", exist_ok=True)

    sizes = [16, 32, 48]

    # Default state (gray)
    for size in sizes:
        create_icon(size, "@", "#cccccc", "#666666", f"icons/default-{size}.png")

    # Verified state (green)
    for size in sizes:
        create_icon(size, "@", "#4CAF50", "#ffffff", f"icons/verified-{size}.png")

    # Error state (red)
    for size in sizes:
        create_icon(size, "@", "#f44336", "#ffffff", f"icons/error-{size}.png")

    print("\nAll icons created successfully!")
    print("You can customize these icons using any image editor.")

if __name__ == "__main__":
    main()
