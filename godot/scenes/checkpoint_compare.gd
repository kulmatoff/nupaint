extends Control

var before: Texture2D
var after: Texture2D
var split := 0.5
var dragging := false
var checker: ImageTexture

func _ready():
    var dialog := get_window()
    dialog.unresizable=false
    dialog.set_deferred("size",Vector2i(dialog.get_parent().get_viewport_rect().size*0.8))
    dialog.move_to_center.call_deferred()
    mouse_default_cursor_shape=CURSOR_HSIZE
    var tile=Image.create_empty(24,24,false,Image.FORMAT_RGB8)
    tile.fill(Color("393c41"))
    for i in [0,12]:tile.fill_rect(Rect2i(i,i,12,12),Color("474b51"))
    checker=ImageTexture.create_from_image(tile)
    resized.connect(queue_redraw)

# Keep both images at the same pixels-per-unit scale even after a canvas resize.
func image_rect() -> Rect2:
    var extent=before.get_size().max(after.get_size())
    var area=Rect2(0,32,size.x,size.y-32)
    var fitted=extent*minf(area.size.x/extent.x,area.size.y/extent.y)
    return Rect2(area.get_center()-fitted*0.5,fitted)

func _gui_input(event):
    if event is InputEventMouseButton and event.button_index==MOUSE_BUTTON_LEFT:
        dragging=event.pressed
        if event.double_click:
            split=0.5
            dragging=false
    elif not (event is InputEventMouseMotion and dragging):
        return
    if dragging:
        var rect=image_rect()
        split=clampf((event.position.x-rect.position.x)/rect.size.x,0.,1.)
    queue_redraw()
    accept_event()

func _draw():
    var rect=image_rect()
    var x=rect.position.x+rect.size.x*split
    var font=get_theme_default_font()
    draw_string(font,Vector2(0,20),"Before · Checkpoint",HORIZONTAL_ALIGNMENT_LEFT,size.x*0.5,14)
    draw_string(font,Vector2(size.x*0.5,20),"After · Current",HORIZONTAL_ALIGNMENT_RIGHT,size.x*0.5,14)
    draw_texture_rect(checker,rect,true)
    var scale_factor=rect.size.x/maxf(before.get_width(),after.get_width())
    # Clip each half independently so transparency never reveals the other image.
    for texture in [before,after]:
        var extent=texture.get_size()*scale_factor
        var target=Rect2(rect.get_center()-extent*0.5,extent)
        var half=Rect2(rect.position,Vector2(x-rect.position.x,rect.size.y)) if texture==before else Rect2(x,rect.position.y,rect.end.x-x,rect.size.y)
        var visible_part=target.intersection(half)
        if visible_part.has_area():
            var source=Rect2((visible_part.position-target.position)/scale_factor,visible_part.size/scale_factor)
            draw_texture_rect_region(texture,visible_part,source)
    var top=Vector2(x,rect.position.y)
    var bottom=Vector2(x,rect.end.y)
    draw_line(top,bottom,Color("15181cd0"),4)
    draw_line(top,bottom,Color.WHITE,2)
    var grip=(top+bottom)*0.5
    draw_circle(grip,15,Color("20262d"))
    draw_arc(grip,15,0,TAU,48,Color.WHITE,1.5,true)
    for side in [-1,1]:
        var arrow=grip+Vector2(8*side,0)
        draw_polyline(PackedVector2Array([arrow+Vector2(-4*side,-5),arrow,arrow+Vector2(-4*side,5)]),Color.WHITE,2,true)
