# KodAct's 3D pictures

The empty pages' and side panel tabs' pictures and the burgundy sphere (`src/ui/art.rs`) are
rendered here by a small ray-marcher (numpy and Pillow only), then bundled
from `assets/images/art/`.

    python3 scripts/render-art/scenes.py assets/images/art            # all
    python3 scripts/render-art/scenes.py assets/images/art docs       # one
    python3 scripts/render-art/sheet.py assets/images/art docs projects design plan agents browser sphere  # contact sheet, in the temp folder

Each picture comes in a dark and a light version, at twice the size it is
drawn (`empty_art` is 160, so 320 x 224; the sphere is 48 x 48).
