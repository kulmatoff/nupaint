extends Node

const Layout=preload("res://scenes/text_layout.gd")
const NAMES=["Rectangle","Oval","Line","Polygon","Text"]
const TEXT=4
const LINE=2
const POLYGON=3
@onready var main=get_parent().main
@onready var canvas=get_parent().canvas
@onready var sidebar=main.get_node("%Sidebar")
var fonts=[]
var tool=-1
var points=[]
var cursor=Vector2.ZERO
var placement=Control.new()
var editing=false
var creating=false
var tag=""
var spec={}
var controls={}
var grips=[]
var sheet
var panel
var input
var preview
var drag_origin
var original
var doc
var dims
var locked_controls={}
var last_size
var pending=false
var before_retro={}
var auto_box=false
const RETRO_FONT="res://fonts/Space_Grotesk/static/SpaceGrotesk-SemiBold.ttf"

func _ready():
    canvas.document.set_meta("shape_projection",_shape_projection)
    _fonts("res://fonts")
    fonts.sort()
    canvas.document.set_meta("art_renderer",_transform_art)
    canvas.document.set_meta("art_surface",_surface)
    canvas.add_child(placement)
    placement.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
    placement.hide()
    placement.gui_input.connect(_pointer)
    placement.draw.connect(_draw_path)
    main.set_meta("placement_cancel",_cancel_placement)
    var text=main.get_node("Tools/TextTool")
    text.toggle_mode=true
    for b in [text,main.get_node("Tools/ShapeTool")]:
        b.add_theme_stylebox_override("normal",main.get_node("%Brush").get_theme_stylebox("normal"))

func _highlight(id):
    var shape=main.get_node("Tools/ShapeTool")
    var text=main.get_node("Tools/TextTool")
    var brush=main.get_node("%Brush")
    text.set_pressed_no_signal(id==TEXT)
    shape.text=["Rect","Oval","Line","Poly"][id]+" ▾" if id in range(4) else "Rect ▾"
    for b in [text,shape]:
        var active=id==TEXT if b==text else id in range(4)
        b.modulate=Color(0.45,0.87,1.) if active else Color.WHITE
        b.add_theme_stylebox_override("normal",brush.get_theme_stylebox("pressed" if active else "normal"))
    for i in 4:shape.get_popup().set_item_checked(i,i==id)

func _cancel_placement():
    if tool>=0:_stop(false)

func _fonts(path):
    for file in ResourceLoader.list_directory(path):
        var name=file.trim_suffix(".remap")
        if name.get_extension().to_lower() in ["ttf","otf","woff","woff2"]:
            fonts.append(path.path_join(name))
    for sub in DirAccess.get_directories_at(path):_fonts(path.path_join(sub))

func start(id):
    if editing and tag=="S":_close(true)
    if editing:return
    canvas.finish_interaction()
    tool=id
    main.highlight_tool(-1)
    _highlight(id)
    points.clear()
    placement.mouse_default_cursor_shape=Control.CURSOR_IBEAM if id==TEXT else Control.CURSOR_CROSS
    placement.show()
    canvas.set_meta("art_active",true)
    canvas.queue_redraw()

func _stop(restore=true):
    if editing:return
    tool=-1
    _highlight(-1)
    if restore:main.highlight_tool(canvas.tool)
    placement.hide()
    points.clear()
    canvas.remove_meta("art_active")
    canvas.queue_redraw()

func _input(e):
    if not e is InputEventKey or not e.pressed or e.echo:return
    if editing:
        if e.keycode==KEY_ESCAPE:_close(false)
        elif e.keycode in [KEY_ENTER,KEY_KP_ENTER] and (tag=="S" or e.ctrl_pressed):_close(true)
        else:return
    elif tool>=0:
        if e.keycode==KEY_ESCAPE:_stop()
        elif e.keycode in [KEY_ENTER,KEY_KP_ENTER]:_finish()
        elif e.keycode==KEY_BACKSPACE and points:
            points.pop_back()
            placement.queue_redraw()
        else:return
    else:return
    get_viewport().set_input_as_handled()

func _constrain(kind,anchor,p):
    var delta=p-anchor
    if kind in [LINE,POLYGON]:
        var angle=snappedf(delta.angle(),PI/4)
        return anchor+(Vector2.from_angle(angle)*delta.length()).round()
    var side=maxf(absf(delta.x),absf(delta.y))
    return anchor+Vector2(-side if delta.x<0 else side,-side if delta.y<0 else side)

func _pointer(e):
    if not e is InputEventMouse:return
    placement.accept_event()
    cursor=canvas.image_point(e.position).round()
    if e.shift_pressed and points and tool!=TEXT:cursor=_constrain(tool,points[-1],cursor)
    placement.queue_redraw()
    if not e is InputEventMouseButton:return
    if e.button_index==MOUSE_BUTTON_RIGHT and e.pressed:
        if points:_finish()
        else:_stop()
        return
    if e.button_index!=MOUSE_BUTTON_LEFT:return
    if tool in [LINE,POLYGON]:
        if not e.pressed:
            if tool==LINE and points.size()==1 and canvas.screen_point(points[0]).distance_to(e.position)>5 and cursor!=points[0]:
                points.append(cursor)
                _finish()
            return
        if tool==POLYGON and points.size()>=3 and canvas.screen_point(points[0]).distance_to(e.position)<8:
            _finish()
            return
        if not points or points[-1]!=cursor:points.append(cursor)
        if e.double_click:_finish()
    elif e.pressed:
        points=[cursor]
    elif points:
        points.append(cursor)
        _finish()

func _draw_path():
    if not points:return
    var a=canvas.screen_point(points[0])
    var b=canvas.screen_point(cursor)
    var color=Color("68d7ff")
    if tool in [LINE,POLYGON]:
        var line=PackedVector2Array()
        for p in points:line.append(canvas.screen_point(p))
        line.append(b)
        if tool==POLYGON:line.append(a)
        placement.draw_polyline(line,color,2)
        for p in line:placement.draw_circle(p,3,color)
    elif tool==1:
        var oval=PackedVector2Array()
        for i in 65:oval.append((a+b)*0.5+(b-a)*0.5*Vector2.from_angle(i*TAU/64))
        placement.draw_polyline(oval,color,2)
    else:placement.draw_rect(Rect2(a,b-a).abs(),color,false,2)

func _defaults():
    return {"text":"","size":32,"font":"","tracking":0,"leading":0,"align":0,"bold":false,"italic":false,
        "color":canvas.brush_color.to_html(),"fill":"ffffffff","stroke":true,"filled":false,
        "kind":0,"points":[],"widths":[],"x":0,"y":0,"width":240,"height":96}

func _finish():
    if tool<0 or points.size()<(3 if tool==POLYGON else 2):return
    var s=_defaults()
    if tool==TEXT:
        var box=Rect2(points[0],points[1]-points[0]).abs()
        if box.size.length()<4:
            var source=canvas.document.layer_source()
            if source.begins_with("T"):
                var old=JSON.parse_string(source.substr(1))
                if old is Dictionary and old.has("width") and Rect2(old.x,old.y,old.width,old.height).has_point(source_transform(old).affine_inverse()*canvas.document.source_point(points[0])):
                    edit()
                    return
            box.size=Vector2(maxf(64,canvas.document.document_width()-box.position.x),96)
        s.x=box.position.x
        s.y=box.position.y
        s.width=maxf(1,box.size.x)
        s.height=maxf(1,box.size.y)
    else:
        for p in points:
            s.points.append([p.x,p.y])
            s.widths.append(3)
        s.kind=tool
        _stop()
        var size=Vector2i(canvas.document.document_width(),canvas.document.document_height())
        canvas.new_shape(NAMES[s.kind],"S"+JSON.stringify(s,"",true,true),Layout.shape(s,source_transform(s),size))
        if canvas.transforming_shape():_begin(true,"S",s)
        return
    _begin(true,"T",s)

func _shape_projection(source,size,rect,quad):
    var data=JSON.parse_string(source.substr(1))
    if not data is Dictionary or not data.has("points"):return PackedByteArray()
    return Layout.shape(data,source_transform(data),size,rect,quad)


func edit():
    if editing:return
    var source=canvas.document.layer_source()
    if not source.begins_with("T"):return
    var data=JSON.parse_string(source.substr(1))
    if not data is Dictionary:return
    data.merge(_defaults())
    _begin(false,"T",data)

func source_transform(s):
    var a=s.get("affine",[1,0,0,1,0,0])
    return Transform2D(Vector2(a[0],a[1]),Vector2(a[2],a[3]),Vector2(a[4],a[5]))

# Render the uncut source in its own coordinates. The Rust compositor
# adds effect margins and clips the projected result to the document.
func _surface(source,op):
    var s=JSON.parse_string(source.substr(1))
    if not s is Dictionary:return []
    var tr=op*source_transform(s)
    var bounds
    var text=source.begins_with("T")
    if text:
        if not s.has("text") or not s.has("width"):return []
        bounds=tr*Rect2(s.x,s.y,s.width,s.height)
    else:
        if not s.has("points") or s.points.size()<2 or not s.get("widths",[]):return []
        bounds=Rect2(Vector2(s.points[0][0],s.points[0][1]),Vector2.ZERO)
        for p in s.points:bounds=bounds.expand(Vector2(p[0],p[1]))
        bounds=tr*bounds
        bounds=bounds.grow(s.widths.max()*0.5)
    var origin=bounds.position.floor()-Vector2.ONE
    var size=Vector2i(bounds.end.ceil()-origin+Vector2.ONE)
    if size.x<1 or size.y<1 or size.x>8192 or size.y>8192:return []
    tr.origin-=origin
    var bytes=Layout.raster(s,fonts,tr,size) if text else Layout.shape(s,tr,size)
    if bytes.size()!=size.x*size.y*4:return []
    return [Vector2i(origin),size,bytes]

func _transform_art(source,op,size):
    var s=JSON.parse_string(source.substr(1))
    if not s is Dictionary or not (s.has("text") or s.has("points")):return PackedByteArray()
    var tr=op*source_transform(s)
    return Layout.raster(s,fonts,tr,size) if source[0]=="T" else Layout.shape(s,tr,size)

func _begin(create,category,data):
    _stop()
    if category=="T":canvas.finish_interaction()
    editing=true
    main.highlight_tool(-1)
    _highlight(TEXT if category=="T" else int(data.kind))
    creating=create
    tag=category
    spec=data
    doc=canvas.document
    dims=Vector2i(doc.document_width(),doc.document_height())
    sheet=Control.new()
    if tag=="T":
        main.set_meta("editing_art",true)
        canvas.set_meta("art_active",true)
    else:sheet.mouse_filter=Control.MOUSE_FILTER_IGNORE
    main.add_child(sheet)
    sheet.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
    panel=PanelContainer.new()
    var column=sidebar.get_node("Column")
    column.add_child(panel)
    column.move_child(panel,0)
    panel.size_flags_vertical=Control.SIZE_EXPAND_FILL
    panel.size_flags_stretch_ratio=2.6 if tag=="T" else 1.8
    panel.add_theme_stylebox_override("panel",main.get_node("%ColorCard").get_theme_stylebox("panel"))
    if tag=="T":
        # Text owns a pending document action. Keep other sidebar controls
        # from changing layers while the caret is active.
        for child in column.get_children():
            if child!=panel and child is Control:
                locked_controls[child]=child.mouse_behavior_recursive
                child.mouse_behavior_recursive=Control.MOUSE_BEHAVIOR_DISABLED
        sheet.clip_contents=true
        sheet.offset_right=-sidebar.size.x
        last_size=main.size
    var box=VBoxContainer.new()
    panel.add_child(box)
    var row=HBoxContainer.new()
    box.add_child(row)
    var title=Label.new()
    title.text="Text" if tag=="T" else "Transform · "+NAMES[int(spec.kind)]
    title.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    title.clip_text=true
    row.add_child(title)
    for apply in [false,true]:
        var b=Button.new()
        b.text="Done" if apply else "Cancel"
        row.add_child(b)
        b.pressed.connect(_close.bind(apply))
    var scroll=ScrollContainer.new()
    scroll.size_flags_vertical=Control.SIZE_EXPAND_FILL
    scroll.horizontal_scroll_mode=ScrollContainer.SCROLL_MODE_DISABLED
    box.add_child(scroll)
    var settings=VBoxContainer.new()
    settings.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    scroll.add_child(settings)
    preview=TextureRect.new()
    preview.texture_filter=CanvasItem.TEXTURE_FILTER_NEAREST
    preview.mouse_filter=Control.MOUSE_FILTER_IGNORE
    preview.expand_mode=TextureRect.EXPAND_IGNORE_SIZE
    preview.size=Vector2(dims)
    sheet.add_child(preview)
    sheet.move_child(preview,0)
    var preset=OptionButton.new()
    controls.preset=preset
    preset.add_item("None" if creating else "Keep current")
    preset.add_item("Retro 3D")
    preset.tooltip_text="Retro 3D replaces layer effects with six editable shaders."
    _row(settings,"Preset",preset)
    before_retro={}
    auto_box=false
    preset.item_selected.connect(func(_i):
        if tag=="S":
            _update()
            return
        _retro_type(_i==1)
        if creating:preview.texture=null
        else:
            doc.cancel_action()
            doc.begin_action()
        _update())
    if tag=="S":
        preview.hide()
        _shape(settings)
        return
    _text(settings)
    if not creating:doc.begin_action()
    _update()

func _retro_type(on):
    if on:
        for key in ["font","size","color","height","width","bold","italic"]:before_retro[key]=spec[key]
        spec.font=RETRO_FONT
        spec.size=128
        spec.color="ffffffff"
        spec.bold=false
        spec.italic=false
        spec.text=input.text
        auto_box=true
        _fit_retro()
    else:
        auto_box=false
        spec.merge(before_retro,true)
    controls.font.text=spec.font.get_file().get_basename() if spec.font else "Default"
    controls.color.chip.color=Color.html(spec.color)
    for key in ["bold","italic"]:controls[key].set_pressed_no_signal(spec[key])
    for key in ["size","width","height"]:
        controls[key].set_value_no_signal(spec[key])
        controls[key].queue_redraw()

func _fit_retro():
    var font=Layout.font_for(spec,fonts)
    var needed=font.get_multiline_string_size(input.text if input.text else "M",HORIZONTAL_ALIGNMENT_LEFT,-1,int(spec.size))
    spec.width=maxf(spec.width,ceil(needed.x)+4)
    spec.height=maxf(spec.height,ceil(needed.y)+4)
    for key in ["width","height"]:controls[key].set_value_no_signal(spec[key])

func _row(box,label,widget):
    var row=HFlowContainer.new()
    widget.custom_minimum_size.x=100
    box.add_child(row)
    var caption=Label.new()
    caption.text=label
    caption.custom_minimum_size.x=82
    row.add_child(caption)
    widget.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    row.add_child(widget)

func _number(box,key,caption,low,high):
    var field=DragField.new()
    field.min_value=low
    field.max_value=high
    field.step=1
    field.sensitivity=1
    field.precision=0
    field.value=spec[key]
    _row(box,caption,field)
    controls[key]=field
    field.value_changed.connect(func(v):
        if key in ["width","height"]:auto_box=false
        spec[key]=v
        if tag=="T":_update())

func _check(box,key,caption):
    var check=CheckBox.new()
    controls[key]=check
    check.text=caption
    check.button_pressed=spec[key]
    box.add_child(check)
    check.toggled.connect(func(on):
        spec[key]=on
        _update())

func _color(box,key,label):
    var swatch=preload("res://scenes/color_swatch.tscn").instantiate()
    swatch.custom_minimum_size.y=30
    _row(box,label,swatch)
    controls[key]=swatch
    swatch.chip.color=Color.html(spec[key])
    swatch.color_changed.connect(func():
        spec[key]=swatch.chip.color.to_html()
        _update())

func _text(box):
    var font_button=Button.new()
    controls.font=font_button
    font_button.text=spec.font.get_file().get_basename() if spec.font else "Default"
    font_button.clip_text=true
    font_button.tooltip_text="Preview fonts"
    _row(box,"Font",font_button)
    var list=ScrollContainer.new()
    list.custom_minimum_size.y=192
    list.horizontal_scroll_mode=ScrollContainer.SCROLL_MODE_DISABLED
    box.add_child(list)
    list.hide()
    var samples=VBoxContainer.new()
    samples.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    list.add_child(samples)
    font_button.pressed.connect(func():
        list.visible=not list.visible
        if samples.get_child_count():return
        for path in [""]+fonts:
            var b=Button.new()
            b.text=path.get_file().get_basename() if path else "Default"
            b.tooltip_text=b.text
            b.clip_text=true
            b.alignment=HORIZONTAL_ALIGNMENT_LEFT
            b.custom_minimum_size.y=30
            samples.add_child(b)
            b.pressed.connect(func():
                spec.font=path
                font_button.text=b.text
                list.hide()
                _update()))
    list.draw.connect(_load_samples.bind(list,samples))
    list.get_v_scroll_bar().value_changed.connect(func(_v):list.queue_redraw())
    _number(box,"size","Size",1,512)
    _color(box,"color","Color")
    var style=HBoxContainer.new()
    box.add_child(style)
    _check(style,"bold","Bold")
    _check(style,"italic","Italic")
    var alignment=OptionButton.new()
    for label in ["Left","Center","Right"]:alignment.add_item(label)
    alignment.select(int(spec.align))
    _row(box,"Align",alignment)
    alignment.item_selected.connect(func(i):
        spec.align=i
        _update())
    _number(box,"tracking","Tracking",-20,128)
    _number(box,"leading","Leading",-64,256)
    for key in ["x","y","width","height"]:_number(box,key,key.capitalize(),1 if key in ["width","height"] else -32768,32768)
    input=TextEdit.new()
    input.text=spec.text
    input.wrap_mode=TextEdit.LINE_WRAPPING_BOUNDARY
    input.autowrap_mode=TextServer.AUTOWRAP_WORD_SMART
    input.add_theme_stylebox_override("normal",StyleBoxEmpty.new())
    input.add_theme_stylebox_override("focus",StyleBoxEmpty.new())
    input.add_theme_color_override("font_color",Color.TRANSPARENT)
    input.add_theme_color_override("caret_color",Color("53caff"))
    input.add_theme_color_override("selection_color",Color("389cef60"))
    input.get_v_scroll_bar().modulate.a=0
    input.get_h_scroll_bar().modulate.a=0
    sheet.add_child(input)
    input.draw.connect(func():input.draw_rect(Rect2(Vector2.ZERO,input.size),Color("68d7ff"),false,-1))
    input.text_changed.connect(func():
        spec.text=input.text
        if auto_box:_fit_retro()
        _update())
    input.grab_focus.call_deferred()
    input.set_caret_line(input.get_line_count()-1)
    input.set_caret_column(input.get_line(input.get_caret_line()).length())
    for dir in [Vector2(-1,-1),Vector2.UP,Vector2(1,-1),Vector2.RIGHT,Vector2.ONE,Vector2.DOWN,Vector2(-1,1),Vector2.LEFT,Vector2.ZERO]:
        _handle(dir)

func _load_samples(list,samples):
    for i in range(1,samples.get_child_count()):
        var b=samples.get_child(i)
        if b.has_theme_font_override("font") or not b.get_global_rect().intersects(list.get_global_rect()):continue
        b.add_theme_font_override("font",load(fonts[i-1]))

func _shape(box):
    if spec.kind!=LINE:
        _check(box,"filled","Fill")
        _color(box,"fill","Fill color")
        _check(box,"stroke","Stroke")
    _color(box,"color","Line color")
    for i in (spec.points.size() if spec.kind==LINE else 1):
        var key="width"+str(i)
        spec[key]=spec.widths[i]
        _number(box,key,"Point "+str(i+1) if spec.kind==LINE else "Thickness",1,512)
        controls[key].value_changed.connect(func(v):
            spec.widths[i]=v
            if spec.kind!=LINE:spec.widths.fill(v)
            _update())
    if spec.kind in [LINE,POLYGON]:
        var toggle=CheckButton.new()
        toggle.text="Adjust points"
        box.add_child(toggle)
        for i in spec.points.size():
            _handle(i)
            grips.back()[0].hide()
        toggle.toggled.connect(func(on):
            for entry in grips:entry[0].visible=on)

func _handle(dir):
    var grip=ColorRect.new()
    grip.color=Color("65d1ff")
    grip.size=Vector2(32,12) if tag=="T" and dir==Vector2.ZERO else Vector2(10,10)
    grip.mouse_default_cursor_shape=Control.CURSOR_MOVE
    sheet.add_child(grip)
    grip.gui_input.connect(_drag.bind(grip,dir))
    grips.append([grip,dir])

func _view():
    var origin=canvas.screen_point(Vector2.ZERO)
    return Transform2D(canvas.screen_point(Vector2.RIGHT)-origin,canvas.screen_point(Vector2.DOWN)-origin,origin+canvas.global_position)

func _drag(e,grip,dir):
    if not e is InputEventMouse:return
    grip.accept_event()
    var point=_view().affine_inverse()*(grip.global_position+e.position)
    if tag=="S":point=canvas.shape_point(point,true)
    elif not creating:point=doc.source_point(point)
    var local=source_transform(spec).affine_inverse()*point
    if e is InputEventMouseButton and e.pressed:
        drag_origin=local
        original=spec.duplicate(true)
    elif e is InputEventMouseMotion and e.button_mask&MOUSE_BUTTON_MASK_LEFT and original:
        var delta=(local-drag_origin).round()
        if tag=="S":
            var p=Vector2(original.points[dir][0],original.points[dir][1])+delta
            if e.shift_pressed:
                var a=original.points[dir-1 if dir else 1]
                p=_constrain(int(spec.kind),Vector2(a[0],a[1]),p)
            spec.points[dir]=[p.x,p.y]
        else:
            if dir!=Vector2.ZERO:auto_box=false
            var lo=Vector2(original.x,original.y)
            var hi=lo+Vector2(original.width,original.height)
            if dir==Vector2.ZERO:
                lo+=delta
                hi+=delta
            if dir.x<0:lo.x=minf(lo.x+delta.x,hi.x-1)
            if dir.y<0:lo.y=minf(lo.y+delta.y,hi.y-1)
            if dir.x>0:hi.x=maxf(lo.x+1,hi.x+delta.x)
            if dir.y>0:hi.y=maxf(lo.y+1,hi.y+delta.y)
            spec.x=lo.x
            spec.y=lo.y
            spec.width=hi.x-lo.x
            spec.height=hi.y-lo.y
            for key in ["x","y","width","height"]:controls[key].set_value_no_signal(spec[key])
        _update()

func _project(point):
    var p=source_transform(spec)*point
    if tag=="S":return _view()*canvas.shape_point(p,false)
    return _view()*(p if creating else doc.projected_point(p))

func _update():
    if not editing:return
    if tag=="S":
        var clean=spec.duplicate(true)
        for i in spec.widths.size():clean.erase("width"+str(i))
        canvas.preview_shape("S"+JSON.stringify(clean,"",true,true),_pixels(),controls.preset.selected==1)
        return
    pending=true
    var view=_view()
    preview.position=view.origin
    preview.scale=Vector2(view.x.x,view.y.y)
    var tr=view*source_transform(spec)
    input.add_theme_font_override("font",Layout.font_for(spec,fonts))
    input.add_theme_font_size_override("font_size",int(spec.size))
    input.add_theme_constant_override("line_spacing",int(spec.leading))
    var start=Vector2(spec.x,spec.y)
    var origin=_project(start)
    var basis=Transform2D((_project(start+Vector2(spec.width,0))-origin)/spec.width,(_project(start+Vector2(0,spec.height))-origin)/spec.height,origin)
    input.position=origin
    input.rotation=basis.get_rotation()
    input.scale=basis.get_scale()
    input.size=Vector2(spec.width,spec.height)
    input.queue_redraw()
    for entry in grips:
        var dir=entry[1]
        var grip=entry[0]
        var pos=Vector2(spec.x,spec.y)+Vector2(spec.width,spec.height)*(dir+Vector2.ONE)*0.5
        if dir==Vector2.ZERO:pos.y=spec.y
        else:
            var axis=tr.basis_xform(dir/tr.get_scale().abs())
            var sector=posmod(roundi(axis.angle()/(PI/4)),4)
            grip.mouse_default_cursor_shape=[Control.CURSOR_HSIZE,Control.CURSOR_FDIAGSIZE,Control.CURSOR_VSIZE,Control.CURSOR_BDIAGSIZE][sector]
        grip.position=_project(pos)-grip.size/2
        if tag=="T" and dir==Vector2.ZERO:grip.position.y-=20

func _pixels():
    var tr=source_transform(spec)
    return Layout.raster(spec,fonts,tr,dims) if tag=="T" else Layout.shape(spec,tr,dims)

func _process(_delta):
    if canvas.transforming_shape() and not editing:
        var data=JSON.parse_string(canvas.document.layer_source().substr(1))
        if data is Dictionary and data.get("points",[]).size()>=2:
            data.merge(_defaults())
            _begin(false,"S",data)
    if not editing:return
    var picker=main.get_node("%ColorScroll")
    if picker.custom_minimum_size.y>0:
        picker.custom_minimum_size.y=minf(220,main.size.y*0.25)
    if tag=="S":
        if not canvas.transforming_shape():
            _dispose()
            return
        for entry in grips:
            if entry[0].visible:
                var p=spec.points[entry[1]]
                entry[0].position=_project(Vector2(p[0],p[1]))-entry[0].size/2
        return
    if main.size!=last_size:
        last_size=main.size
        sheet.offset_right=-sidebar.size.x
        _update()
    if not pending:return
    pending=false
    var data=_pixels()
    if data.size()!=dims.x*dims.y*4:return
    var source=tag+JSON.stringify(spec,"",true,true)
    if not creating:doc.stage_source(doc.selected_layer(),source)
    if controls.preset.selected==1:data=doc.preview_retro(data,creating,source)
    if creating:
        var image=Image.create_from_data(dims.x,dims.y,false,Image.FORMAT_RGBA8,data)
        if preview.texture:preview.texture.update(image)
        else:preview.texture=ImageTexture.create_from_image(image)
    else:
        doc.set_layer_pixels(data)
        canvas.reload_document()

func _close(apply):
    if not editing:return
    if tag=="S":
        if canvas.transforming_shape():
            canvas.end_transform(apply)
    else:
        if not creating:doc.cancel_action()
        if apply and spec.text!="":
            doc.render_art(creating,spec.text.split("\n")[0].left(36),tag+JSON.stringify(spec,"",true,true),_pixels(),4 if controls.preset.selected==1 else 0)
    _dispose()

func _dispose():
    editing=false
    var picker=main.get_node("%ColorScroll")
    if picker.custom_minimum_size.y>0:picker.custom_minimum_size.y=300
    for child in locked_controls:
        if is_instance_valid(child):child.mouse_behavior_recursive=locked_controls[child]
    locked_controls.clear()
    panel.hide()
    panel.queue_free()
    sheet.hide()
    sheet.queue_free()
    controls.clear()
    grips.clear()
    input=null
    if tag=="T":
        main.remove_meta("editing_art")
    _stop()
    canvas.reload_document()
    main.refresh()
