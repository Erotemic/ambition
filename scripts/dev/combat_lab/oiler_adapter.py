"""Review the native Oiler SVG rigs in the shared Combat Lab."""
from functools import lru_cache
from importlib import import_module

FORMS = {'oiler': 'Oiler', 'oiler_buff': 'Oiler (Max Power)'}


def modules():
    return {form: import_module('ambition_sprite2d_renderer.targets.characters.' + form)
            for form in FORMS}


class Sheet:
    def __init__(self, target):
        self.target = target

    def rows(self):
        return self.target.ROWS

    def frame_size(self):
        from ambition_sprite2d_renderer.targets.characters import oiler
        return oiler.FRAME_SIZE

    def render_frame(self, animation, frame_idx, frame_count):
        return self.target._render_frame(animation, frame_idx, frame_count)


@lru_cache(maxsize=2)
def neutral_bounds(target):
    from ambition_sprite2d_renderer.targets.characters import oiler
    n = next(n for row, n, ms in target.ROWS if row == 'idle')
    image = target._render_frame('idle', 0, n)
    doc = target._load_doc('oiler_three_quarter.rig.json')
    frame = doc.frame
    k = int(frame.get('render_scale', 1))
    ground = (frame['ground_y'] + oiler.PAINT_PADDING_TOP) * k
    top = image.getchannel('A').point(lambda a: 255 if a >= 128 else 0).getbbox()[1]
    return frame['center_x'] * k, top, ground


def calibration(sheet, standing_height, left):
    # Keep a fixed rest-pose origin. An attacking limb does not change scale.
    x, top, ground = neutral_bounds(sheet.target)
    w, _ = sheet.frame_size()
    return (w-x if left else x, (ground+top)/2), (ground-top)/standing_height, ground
