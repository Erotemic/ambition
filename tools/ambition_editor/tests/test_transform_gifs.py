"""GIF exports can join published clips with different frame layouts."""

from http.server import ThreadingHTTPServer
from io import BytesIO
import json
from pathlib import Path
import sys
import threading
from urllib.request import urlopen

from PIL import Image, ImageSequence
import yaml

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import server, transform_gifs


def _sheet(out, catalog, name, width, foot_x, colors, ms):
    sheet = Image.new("RGBA", (width * len(colors), 6))
    for index, color in enumerate(colors):
        sheet.putpixel((width * index + foot_x, 4), (*color, 255))
    sheet.save(out / f"{name}.png")
    path = f"{name}_spritesheet.yaml"
    row = {"animation": "transform", "duration_ms": ms,
           "rects": [{"x": width * index, "y": 0, "w": width, "h": 6} for index in range(len(colors))]}
    (out / path).write_text(yaml.safe_dump({"image": f"{name}.png", "frame_width": width, "frame_height": 6,
                                            "body_metrics": {"feet_pixel": {"x": foot_x, "y": 5}}, "rows": [row]}))
    catalog["assets"][name] = {"layout": {"rows": [{"name": "transform", "frames": len(colors)}]}, "products": [path]}
    catalog["products"][path] = {"href": path, "role": "sheet_layout", "tier": "full", "sha256": name}


def _actor(name, parent=None):
    return {"key": "game:" + name, "id": name, "display": name.title(), "provider": "game",
            "relations": {"form_of": parent}, "preview": {"asset": name}}


def test_download_plays_both_published_clips_on_one_baseline(tmp_path):
    catalog = {"assets": {}, "products": {},
               "inventory": {"identities": {"game:train": _actor("train"), "game:robot": _actor("robot", "train")}}}
    outbound = [(130, 12, 30), (145, 16, 34), (160, 20, 38)]
    inbound = [(30, 48, 148), (34, 52, 144), (38, 56, 140)]
    _sheet(tmp_path, catalog, "robot", 12, 4, outbound, 70)
    _sheet(tmp_path, catalog, "train", 16, 7, inbound, 90)

    with ThreadingHTTPServer(("127.0.0.1", 0), server.make_handler(tmp_path, catalog, out=tmp_path)) as http:
        worker = threading.Thread(target=http.serve_forever, daemon=True)
        worker.start()
        try:
            url = f"http://127.0.0.1:{http.server_port}"
            with urlopen(url + "/api/transform-gifs?character=train") as response:
                option, = json.load(response)["options"]
            assert option["form"] == "game:robot"
            with urlopen(url + "/api/transform-gif?character=train&form=game%3Arobot") as response:
                assert response.headers.get_content_type() == "image/gif"
                assert response.headers["Content-Disposition"] == f'inline; filename="{option["filename"]}"'
                data = response.read()
        finally:
            http.shutdown()
            worker.join()

    with Image.open(BytesIO(data)) as gif:
        assert gif.info["loop"] == 0
        frames = [(frame.convert("RGB").getpixel((7, 4)), frame.info["duration"])
                  for frame in ImageSequence.Iterator(gif)]
    assert frames == list(zip(outbound + inbound, [1070, 70, 70, 1090, 90, 90]))

    catalog["assets"].pop("train")
    only = transform_gifs.select(catalog, "game:robot")
    assert only.label == "Train → Robot"
    with Image.open(BytesIO(transform_gifs.encode(catalog, tmp_path, only, hold_ms=300))) as gif:
        assert [frame.info["duration"] for frame in ImageSequence.Iterator(gif)] == [370, 70, 370]


def test_family_with_several_forms_lists_each_arrival(tmp_path):
    actors = [_actor("normal"), _actor("touched", "normal"), _actor("void", "normal")]
    catalog = {"assets": {}, "products": {}, "inventory": {"identities": {actor["key"]: actor for actor in actors}}}
    for actor in actors:
        _sheet(tmp_path, catalog, actor["id"], 12, 4, [(130, 12, 30), (160, 20, 38)], 70)
    options = transform_gifs.sequences(catalog, "void")
    assert {entry.form: entry.clips for entry in options} == {
        actor["key"]: (transform_gifs.Clip(actor["id"], "transform"),) for actor in actors
    }
