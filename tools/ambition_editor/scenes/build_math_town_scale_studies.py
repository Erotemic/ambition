"""Build facade scale studies. These are not runtime room recipes."""
from build_math_town_studies import card, distant, foreground, save, tile_wall

# Exterior widths and heights are in the same world units as the interiors.
# The terrace positions are a layout proposal, not current LDtk coordinates.
# The entrance apertures have the dimensions of the interior exit zones.
BUILDINGS = (
    ('cafe', 520, 0, 620, 195),
    ('office', 1500, 96, 680, 300),
    ('observatory', 2530, 192, 850, 475),
)


def main():
    cards = []
    distant(cards, base=-220)
    segments = [(0, 1010, 0), (1010, 2020, 96), (2020, 3100, 192)]
    for i, (a, b, y) in enumerate(segments):
        tile_wall(cards, f'study-terrace-{i}', a, y, b-a, 280, 0,
                  'ground', variant='retaining_plain')
    for name, x, y, _, _ in BUILDINGS:
        card(cards, name, 'scale_'+name, x, y-16, 0, 1,
             'scale-study-building', paint=4)
    foreground(cards, segments)
    for name, x, y, height, target_y in BUILDINGS:
        save('math_town_scale_'+name, cards, (x, target_y, height), (x-76,y))
    save('math_town_scale_overview', cards, (1550, 430, 1800), (444,0))


if __name__ == '__main__':
    main()
