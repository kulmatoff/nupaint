extends RefCounted

static func font_for(s,fonts):
    var base=ThemeDB.fallback_font
    if s.font in fonts:
        base=load(s.font)
    if not s.tracking and not s.bold and not s.italic:return base
    var variation=FontVariation.new()
    variation.base_font=base
    variation.spacing_glyph=int(s.tracking)
    variation.variation_embolden=0.7 if s.bold else 0.0
    if s.italic:variation.variation_transform=Transform2D(Vector2.RIGHT,Vector2(-0.2,1),Vector2.ZERO)
    return variation

static func raster(s,fonts,transform,dims):
    return PaintDocument.artwork_text(dims,transform,Rect2(s.x,s.y,s.width,s.height),s.text,
        font_for(s,fonts),int(s.size),s.leading,int(s.align),Color.html(s.color))

static func shape(s,transform,dims,rect=Rect2(),quad=PackedVector2Array()):
    var path=PackedVector2Array()
    for point in s.points:path.append(Vector2(point[0],point[1]))
    return PaintDocument.draw_projected_shape(dims,transform,int(s.kind),path,PackedFloat32Array(s.widths),
        Color.html(s.fill) if s.filled else Color.TRANSPARENT,
        Color.html(s.color) if s.stroke else Color.TRANSPARENT,rect,quad)
