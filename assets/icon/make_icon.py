"""Gera o ícone do Improve Chess (assets/icon/*.png e icon.ico).

Cavalo (glifo da DejaVu Sans, já embutida no app) sobre um tabuleiro
estilizado, com um capelo de formatura (aprendizado) e uma seta de progresso.
Uso: python3 assets/icon/make_icon.py  (requer Pillow)
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
FONT = HERE.parent / "fonts" / "DejaVuSans.ttf"
S = 1024  # desenho em alta resolução; as demais saem por redução

BG = (27, 74, 92)          # azul-petróleo
BOARD_LIGHT = (44, 99, 117)
KNIGHT = (247, 240, 226)   # marfim
OUTLINE = (16, 44, 56)
CAP = (24, 28, 36)
GOLD = (242, 178, 52)


def draw() -> Image.Image:
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    radius = 200
    d.rounded_rectangle([0, 0, S - 1, S - 1], radius, fill=BG)

    # Tabuleiro estilizado na metade de baixo (casas claras alternadas).
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius, fill=255)
    board = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    b = ImageDraw.Draw(board)
    cell = S // 8
    for row in range(5, 8):
        for col in range(8):
            if (row + col) % 2 == 0:
                b.rectangle([col * cell, row * cell, (col + 1) * cell, (row + 1) * cell], fill=BOARD_LIGHT)
    img.alpha_composite(Image.composite(board, Image.new("RGBA", (S, S)), mask))

    # Seta de progresso subindo por trás do cavalo.
    d.line([(150, 800), (330, 640), (470, 700), (800, 330)], fill=GOLD, width=44, joint="curve")
    d.polygon([(860, 250), (700, 300), (820, 420)], fill=GOLD)

    # Cavalo: glifo ♞ com contorno escuro.
    font = ImageFont.truetype(str(FONT), 760)
    glyph = "♞"
    box = d.textbbox((0, 0), glyph, font=font, stroke_width=28)
    w, h = box[2] - box[0], box[3] - box[1]
    x = (S - w) // 2 - box[0] - 30
    y = S - h - box[1] - 70
    d.text((x, y), glyph, font=font, fill=KNIGHT, stroke_width=28, stroke_fill=OUTLINE)

    # Capelo de formatura sobre a cabeça do cavalo.
    cx, cy = x + box[0] + w * 0.42, y + box[1] + 45
    top = [(cx - 210, cy), (cx + 10, cy - 95), (cx + 230, cy), (cx + 10, cy + 95)]
    d.polygon([(cx - 120, cy + 30), (cx + 140, cy + 30), (cx + 130, cy + 130), (cx - 110, cy + 130)], fill=CAP)
    d.polygon(top, fill=CAP, outline=OUTLINE)
    d.line([(cx + 10, cy), (cx + 200, cy + 40), (cx + 200, cy + 170)], fill=GOLD, width=16)
    d.ellipse([cx + 178, cy + 160, cx + 222, cy + 210], fill=GOLD)
    d.ellipse([cx - 4, cy - 14, cx + 24, cy + 14], fill=GOLD)
    return img


def main() -> None:
    big = draw()
    for size in (16, 32, 48, 64, 128, 256, 512):
        big.resize((size, size), Image.LANCZOS).save(HERE / f"icon-{size}.png")
    big.save(HERE / "icon-1024.png")
    big.save(HERE / "icon.ico", sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])


if __name__ == "__main__":
    main()
