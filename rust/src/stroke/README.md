# Brush engine

effects routes spaced dabs, curve smooths paths, brush calculates coverage and blend combines colors. blur and smear implement sampling effects. tests contains regression cases.

Declare a sibling module in stroke.rs and dispatch the effect from effects. Keep per-stroke data local, reset it on press and bound sampling to the surface. Add tests for a single dab, overlapping dabs and canvas edges.
