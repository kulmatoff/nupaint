# Pixel storage

paint_surface.rs defines row storage. composite blends surfaces, polygon rasterizes shapes and flood provides direct flood operations. Interactive fill uses ../fill_preview.rs.

Add a pixel algorithm as a sibling module declared in paint_surface.rs. Clip bounds before indexing, materialize only changed rows and test transparent pixels and edge coordinates.
