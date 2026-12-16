# Package the BS master artwork for Windows, Linux and macOS.
import os
from PIL import Image

def save(img, path, size):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.resize((size, size), Image.LANCZOS).save(path)


light = dark = Image.open("packaging/BlazeStitch.png").convert("RGBA")
save(light, "packaging/macos/AppIcon.png", 1254)
save(dark, "packaging/macos/AppIcon-dark.png", 1254)
save(light, "src/studio/AppIcon-256.png", 256)
save(light, "src/studio/AppIcon-128.png", 128)
save(dark, "src/studio/AppIcon-dark-128.png", 128)
save(light, "packaging/linux/AppIcon-512.png", 512)
light.resize((256, 256), Image.LANCZOS).save(
    "packaging/windows/AppIcon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
for name, im in (("AppIcon.icns", light), ("AppIcon-dark.icns", dark)):
    im.resize((1024, 1024), Image.LANCZOS).save("packaging/macos/" + name)
print("icons written")
