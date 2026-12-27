# Canvas interaction

pointer routes events, actions manages edits, painting drives strokes and cursor draws feedback. tiles handles texture updates, view handles zoom and pan, navigator draws the overview and loupe magnifies pixels. fill and similar share tolerance controls. selection manages gestures and mask handles coverage. warp distorts pixels. transform handles interactive previews and transform_math provides geometry.

Declare a new module in paint_canvas.rs. Route press, motion and release through pointer. Keep preview state separate from committed pixels, support cancellation and finish_interaction, respect the mask and invalidate only affected tiles. For a new color matching tool sample the active layer and reuse tolerance and loupe.
