# Natural pasta cavern: intertwined geology (V16)

The new scene `noodle_natural_pasta_cavern_tangles.json` is a second composition
of the V15 natural cavern. The original recipe and artworks are preserved.
The lasagna, play-plane references, and all animated liquid cards are unchanged.
New ribbons are sampled planar paths painted as successive local cross-sections;
this avoids self-intersection holes in long looped strands. The cards have no
projected side or top faces. Depth is an independent scene-placement choice.
Vegetation and the eight new geology targets use single-frame idle rows.

`noodle_pasta_tangle_study.json` isolates the material and silhouette vocabulary.
Run from the checkout root, for example:

```bash
PYTHONPATH=tools/ambition_editor python -m asset_index.scene_preview \
  tools/ambition_editor/scenes/noodle_natural_pasta_cavern_tangles.json \
  --assets source --source-density 2 --yaw 18 --pitch 8 \
  --out .agent/scene_previews/pasta_tangles
```

The aperture pieces are designed to extend past the upper camera boundary; do
not use their rectangular upper margins as free-standing terrain. The two new
recipes are offline studies only; they do not supply runtime collision or room
placement data. The installation is cumulative from repaired V14, including V15.
