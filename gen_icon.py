"""生成 proxy-launcher 的图标：app.ico（多尺寸）与 icon64.rgba（供 egui 窗口图标使用）。"""
from PIL import Image, ImageDraw
import os

S = 1024  # 超采样画布
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)))


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def rounded_mask(size, radius):
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=radius, fill=255)
    return m


def gradient(size, c0, c1):
    img = Image.new("RGB", (size, size))
    px = img.load()
    for y in range(size):
        for x in range(size):
            t = (x + y) / (2 * (size - 1))
            px[x, y] = lerp(c0, c1, t)
    return img


# 深蓝 → 青蓝的斜向渐变圆角方块
base = gradient(S, (29, 78, 216), (14, 165, 233)).convert("RGBA")
base.putalpha(rounded_mask(S, int(S * 0.22)))

# 轻微的内描边高光，让边缘更立体
hl = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(hl)
d.rounded_rectangle([S * 0.035, S * 0.035, S * 0.965, S * 0.965],
                    radius=int(S * 0.20), outline=(255, 255, 255, 70), width=int(S * 0.02))
base = Image.alpha_composite(base, hl)

d = ImageDraw.Draw(base)

# 白色纸飞机（启动 / 加速的意象），朝右上
cx, cy = S * 0.50, S * 0.50
w = S * 0.030  # 线宽

def P(x, y):
    return (cx + x * S, cy + y * S)

# 机身主体：一个指向上右的三角
body = [P(-0.26, 0.16), P(0.30, -0.30), P(-0.02, 0.30)]
d.polygon(body, fill=(255, 255, 255, 255))

# 机翼（右下那片）
wing = [P(-0.02, 0.30), P(0.30, -0.30), P(0.02, 0.02)]
d.polygon(wing, fill=(219, 234, 254, 255))

# 机翼折痕
d.line([P(-0.02, 0.30), P(0.02, 0.02)], fill=(59, 130, 246, 255), width=int(w))

# 机尾小三角（深一点，做出层次）
tail = [P(-0.26, 0.16), P(-0.02, 0.30), P(-0.10, 0.42)]
d.polygon(tail, fill=(147, 197, 253, 255))

final = base.resize((256, 256), Image.LANCZOS)
final.save(os.path.join(OUT, "app.ico"), format="ICO",
           sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

ico64 = base.resize((64, 64), Image.LANCZOS)
raw = ico64.tobytes()
with open(os.path.join(OUT, "icon64.rgba"), "wb") as f:
    f.write(raw)

# 生成 Rust 源码，供 egui 窗口图标直接使用
with open(os.path.join(OUT, "src", "icon_data.rs"), "w", encoding="utf-8") as f:
    f.write("// 由 gen_icon.py 生成：64x64 RGBA 像素（预乘 alpha 前的直通值）。\n")
    f.write("pub const ICON_SIZE: u32 = 64;\n")
    f.write("pub const ICON_RGBA: [u8; %d] = [\n" % len(raw))
    for i in range(0, len(raw), 16):
        f.write("    " + ", ".join(str(b) for b in raw[i:i + 16]) + ",\n")
    f.write("];\n")

final.save(os.path.join(OUT, "icon-preview.png"))
print("ok", os.path.getsize(os.path.join(OUT, "app.ico")), "bytes ico")
