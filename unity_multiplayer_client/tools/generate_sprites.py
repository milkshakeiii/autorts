#!/usr/bin/env python3
"""
Sprite generation tool using PixelLab API for Factory Chess game.

Usage:
    export PIXELLAB_API_KEY="your_api_key"
    python generate_sprites.py

API Documentation: https://api.pixellab.ai/v2/docs
"""

import os
import sys
import json
import base64
import time
from pathlib import Path

try:
    import requests
except ImportError:
    print("Please install requests: pip install requests")
    sys.exit(1)

API_BASE = "https://api.pixellab.ai/v2"
API_KEY = os.environ.get("PIXELLAB_API_KEY")

SPRITE_DIR = Path(__file__).parent.parent / "Assets" / "Sprites" / "FactoryChess"

# Sprite definitions: (filename, description, width, height)
SPRITES = {
    "Buildings": [
        ("resource_cell.png", "pixel art top-down factory game tile, glowing purple crystal ore deposit on dark metal floor tile, industrial style, clean edges", 64, 64),
        ("sword_factory.png", "pixel art top-down factory game tile, red forge anvil machine that produces swords, industrial factory building, smoke effect", 64, 64),
        ("shield_factory.png", "pixel art top-down factory game tile, blue assembly machine that produces shields, industrial factory building, mechanical arms", 64, 64),
        ("coin_factory.png", "pixel art top-down factory game tile, golden coin mint press machine, industrial factory building, coins visible", 64, 64),
        ("conveyor.png", "pixel art top-down factory game tile, metal conveyor belt segment with arrow showing direction, industrial, moving belt texture", 64, 64),
        ("inserter.png", "pixel art top-down factory game tile, robotic inserter arm claw on rotating pivot base, industrial automation, mechanical", 64, 64),
        ("output_chute.png", "pixel art top-down factory game tile, funnel chute exit hole in metal floor, dark opening, industrial", 64, 64),
    ],
    "Items": [
        ("resource.png", "pixel art game item icon, purple crystal ore chunk gem, transparent background, clean edges, shiny", 32, 32),
        ("sword.png", "pixel art game item icon, red steel sword weapon, transparent background, clean edges", 32, 32),
        ("shield.png", "pixel art game item icon, blue metal shield armor, transparent background, clean edges", 32, 32),
        ("coin.png", "pixel art game item icon, shiny gold coin with star emblem, transparent background", 32, 32),
    ],
    "RunnerZone": [
        ("sword_runner.png", "pixel art game sprite, menacing red sword flying through air with motion blur trail, attack animation, transparent background", 48, 48),
        ("shield_runner.png", "pixel art game sprite, defensive blue shield with protective glow aura, defense animation, transparent background", 48, 48),
        ("lane_bg.png", "pixel art game background, horizontal battle lane with dark metal floor and warning stripes, tileable, industrial", 256, 64),
    ],
    "UI": [
        ("grid_cell.png", "pixel art UI element, empty grid cell with subtle border, dark gray fill, clean edges", 32, 32),
        ("grid_hover.png", "pixel art UI element, grid cell highlight with green glow border, transparent center", 32, 32),
        ("grid_invalid.png", "pixel art UI element, grid cell highlight with red glow border, transparent center", 32, 32),
    ],
}


def generate_sprite(description: str, width: int, height: int) -> bytes | None:
    """Generate a sprite using PixelLab API."""
    if not API_KEY:
        print("Error: PIXELLAB_API_KEY environment variable not set")
        return None

    headers = {
        "Authorization": f"Bearer {API_KEY}",
        "Content-Type": "application/json",
    }

    # Use the generate-sprite-v2 endpoint
    payload = {
        "description": description,
        "image_size": {"width": width, "height": height},
        "text_guidance_scale": 8.0,
        "style": "pixel-art",
        "detail": "medium",
        "outline": "thin",
        "shading": "soft",
        "no_background": True,
    }

    try:
        response = requests.post(
            f"{API_BASE}/generate-sprite-v2",
            headers=headers,
            json=payload,
            timeout=60,
        )

        if response.status_code == 200:
            data = response.json()
            if "image" in data:
                # Image is base64 encoded
                return base64.b64decode(data["image"])
            elif "images" in data and len(data["images"]) > 0:
                return base64.b64decode(data["images"][0])
        else:
            print(f"API Error {response.status_code}: {response.text}")
            return None

    except requests.exceptions.RequestException as e:
        print(f"Request error: {e}")
        return None


def generate_all_sprites():
    """Generate all sprites for Factory Chess."""
    print("Factory Chess Sprite Generator")
    print("=" * 40)

    if not API_KEY:
        print("\nError: PIXELLAB_API_KEY environment variable not set")
        print("Get your API key from: https://pixellab.ai/account")
        print("\nUsage:")
        print("  export PIXELLAB_API_KEY='your_key_here'")
        print("  python generate_sprites.py")
        return

    # Create directories
    for category in SPRITES.keys():
        (SPRITE_DIR / category).mkdir(parents=True, exist_ok=True)

    total = sum(len(sprites) for sprites in SPRITES.values())
    current = 0

    for category, sprites in SPRITES.items():
        print(f"\nGenerating {category} sprites...")

        for filename, description, width, height in sprites:
            current += 1
            filepath = SPRITE_DIR / category / filename

            if filepath.exists():
                print(f"  [{current}/{total}] Skipping {filename} (exists)")
                continue

            print(f"  [{current}/{total}] Generating {filename}...")

            image_data = generate_sprite(description, width, height)

            if image_data:
                filepath.write_bytes(image_data)
                print(f"    Saved to {filepath}")
            else:
                print(f"    Failed to generate {filename}")

            # Rate limiting
            time.sleep(1)

    print("\nDone!")
    print(f"Sprites saved to: {SPRITE_DIR}")


def create_placeholder_sprites():
    """Create simple placeholder sprites without API."""
    print("Creating placeholder sprites...")

    try:
        from PIL import Image, ImageDraw
    except ImportError:
        print("PIL not available. Using basic colored squares.")
        create_basic_placeholders()
        return

    colors = {
        "resource_cell.png": (128, 0, 128),
        "sword_factory.png": (230, 57, 70),
        "shield_factory.png": (69, 123, 157),
        "coin_factory.png": (244, 162, 97),
        "conveyor.png": (128, 128, 128),
        "inserter.png": (0, 255, 255),
        "output_chute.png": (50, 50, 50),
        "resource.png": (128, 0, 128),
        "sword.png": (255, 0, 0),
        "shield.png": (0, 0, 255),
        "coin.png": (255, 215, 0),
        "sword_runner.png": (230, 57, 70),
        "shield_runner.png": (69, 123, 157),
        "lane_bg.png": (40, 40, 50),
        "grid_cell.png": (60, 60, 70),
        "grid_hover.png": (0, 255, 0),
        "grid_invalid.png": (255, 0, 0),
    }

    for category, sprites in SPRITES.items():
        (SPRITE_DIR / category).mkdir(parents=True, exist_ok=True)

        for filename, _, width, height in sprites:
            filepath = SPRITE_DIR / category / filename
            color = colors.get(filename, (128, 128, 128))

            img = Image.new("RGBA", (width, height), (*color, 255))
            draw = ImageDraw.Draw(img)

            # Draw border
            draw.rectangle([0, 0, width - 1, height - 1], outline=(255, 255, 255, 255), width=2)

            img.save(filepath)
            print(f"  Created {filepath}")

    print("Done!")


def create_basic_placeholders():
    """Create very basic PNG placeholders using pure Python."""
    import struct
    import zlib

    def create_png(width, height, color):
        """Create a simple solid color PNG."""

        def png_chunk(chunk_type, data):
            chunk_len = struct.pack(">I", len(data))
            chunk_crc = struct.pack(">I", zlib.crc32(chunk_type + data) & 0xFFFFFFFF)
            return chunk_len + chunk_type + data + chunk_crc

        # PNG signature
        signature = b"\x89PNG\r\n\x1a\n"

        # IHDR chunk
        ihdr_data = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
        ihdr = png_chunk(b"IHDR", ihdr_data)

        # IDAT chunk (image data)
        raw_data = b""
        for y in range(height):
            raw_data += b"\x00"  # Filter byte
            for x in range(width):
                raw_data += bytes(color)

        compressed = zlib.compress(raw_data)
        idat = png_chunk(b"IDAT", compressed)

        # IEND chunk
        iend = png_chunk(b"IEND", b"")

        return signature + ihdr + idat + iend

    colors = {
        "resource_cell.png": (128, 0, 128),
        "sword_factory.png": (230, 57, 70),
        "shield_factory.png": (69, 123, 157),
        "coin_factory.png": (244, 162, 97),
        "conveyor.png": (128, 128, 128),
        "inserter.png": (0, 255, 255),
        "output_chute.png": (50, 50, 50),
        "resource.png": (128, 0, 128),
        "sword.png": (255, 0, 0),
        "shield.png": (0, 0, 255),
        "coin.png": (255, 215, 0),
        "sword_runner.png": (230, 57, 70),
        "shield_runner.png": (69, 123, 157),
        "lane_bg.png": (40, 40, 50),
        "grid_cell.png": (60, 60, 70),
        "grid_hover.png": (0, 255, 0),
        "grid_invalid.png": (255, 0, 0),
    }

    for category, sprites in SPRITES.items():
        (SPRITE_DIR / category).mkdir(parents=True, exist_ok=True)

        for filename, _, width, height in sprites:
            filepath = SPRITE_DIR / category / filename
            color = colors.get(filename, (128, 128, 128))

            png_data = create_png(width, height, color)
            filepath.write_bytes(png_data)
            print(f"  Created {filepath}")

    print("Done!")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--placeholder":
        create_placeholder_sprites()
    else:
        generate_all_sprites()
