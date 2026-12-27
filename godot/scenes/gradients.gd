extends Node

const TOOL = 22
const FILE = "user://gradients.cfg"
const SWATCH = preload("res://scenes/color_swatch.tscn")
const STEPS = 1024
const SPEC = 18 + 4 * (STEPS + 1)
@onready var main = get_parent()
@onready var canvas = main.get_node("%PaintCanvas")
@onready var shaders = main.get_node("%Shaders")
var library = ConfigFile.new()
var presets = {}
var tool_spec
var dialog
var overlay
var stops
var selected
var dragging
var ramp
var chip
var position_field
var fields
var choices
var picker
var preview
var remove
var preset_name
var edit_tool

func preset(colors):
    var points = []
    for i in colors.size():
        points.append([float(i)/(colors.size()-1),colors[i]])
    return {points=points, modes=[0,0,0,0], coords=[0,0.5,1,0.5]}

func _ready():
    presets = {
        "Black to white":preset(["000000","ffffff"]),
        "Fade":preset(["000000ff","00000000"]),
        "Dusk":preset(["281452","aa3679","ff7854","ffe4a3"]),
        "Lagoon":preset(["071940","00639a","23dbc4","e0ffda"]),
        "Gold":preset(["522500","f7b02b","fff6c4","bf6500"]),
        "Spectrum":preset(["ff3042","ffcf38","35ea84","20baff","8742ff","ff319c"])
    }
    library.load(FILE)
    if library.has_section("custom"):
        for key in library.get_section_keys("custom"):
            presets[key] = library.get_value("custom",key)
    tool_spec = presets["Black to white"]
    canvas.gradient_data = encode(tool_spec)
    var menu = main.get_node("%Fill").get_popup()
    menu.add_item("Fill    F",1)
    menu.add_item("Gradient    G",TOOL)
    menu.add_separator()
    menu.add_item("Edit gradient…",23)
    menu.id_pressed.connect(func(id):
        main.select_tool(1 if id == 1 else TOOL)
        if id == 23: open(false))
    edit_tool = button(main.get_node("%Brush"),"Edit gradient…",open.bind(false))
    edit_tool.set_anchors_preset(Control.PRESET_RIGHT_WIDE)
    edit_tool.offset_left = 6
    edit_tool.offset_right = 6 + edit_tool.get_combined_minimum_size().x
    edit_tool.offset_top = 0
    edit_tool.offset_bottom = 0
    edit_tool.visible = false
    main.get_node("%Fill").tooltip_text = "Fill (F) or Gradient (G) · Drag to set direction, click to use preset coordinates"
    var body = shaders.find_child("GradientSettings",true,false)
    var edit = button(body,"Edit stops and presets…",open.bind(true))
    body.move_child(edit,0)

func _process(_delta):
    edit_tool.visible = canvas.tool == TOOL and not canvas.has_meta("art_active")

func gradient(spec):
    var g = Gradient.new()
    var offsets = PackedFloat32Array()
    var colors = PackedColorArray()
    for point in spec.points:
        offsets.append(point[0])
        colors.append(Color.from_string(point[1],Color.BLACK))
    g.offsets = offsets
    g.colors = colors
    g.interpolation_mode = int(spec.modes[2])
    g.interpolation_color_space = int(spec.modes[3])
    return g

# See paint_document/gradient.rs for the project representation.
func encode(spec):
    var data = PackedByteArray()
    data.resize(SPEC)
    data[0] = spec.modes[0]
    data[1] = spec.modes[1]
    for i in 4:
        data.encode_float(2+i*4,spec.coords[i])
    var g = gradient(spec)
    for i in STEPS+1:
        var c = g.sample(float(i)/STEPS).clamp()
        var k = 18+i*4
        data[k] = c.r8
        data[k+1] = c.g8
        data[k+2] = c.b8
        data[k+3] = c.a8
    data.append_array(JSON.stringify(spec).to_utf8_buffer())
    return data

func button(parent,title,action):
    var b = Button.new()
    b.text = title
    parent.add_child(b)
    b.pressed.connect(action)
    return b

func row(parent):
    var box = HBoxContainer.new()
    parent.add_child(box)
    return box

func field(parent,title):
    var f = DragField.new()
    f.caption = title
    if title != "Stop" and overlay:
        f.min_value = -1000
        f.max_value = 1000
    f.precision = 1
    f.step = 0.1
    f.suffix = "%"
    f.show_progress = true
    f.size_flags_horizontal = Control.SIZE_EXPAND_FILL
    parent.add_child(f)
    return f

func open(shader):
    overlay = shader
    var saved = canvas.document.gradient_settings() if overlay else PackedByteArray()
    var spec = tool_spec
    if saved.size()>SPEC:
        var decoded = JSON.parse_string(saved.slice(SPEC).get_string_from_utf8())
        if decoded is Dictionary and decoded.has_all(["points","coords","modes"]):
            spec = decoded
            var values = shaders.gradient_values()
            for i in 4: spec.coords[i] = values[i]/100.
            for i in 2: spec.modes[i] = int(values[4+i])
    dialog = ConfirmationDialog.new()
    dialog.title = "Gradient overlay" if overlay else "Gradient tool"
    dialog.ok_button_text = "Apply" if overlay else "Use gradient"
    (shaders if overlay else main).add_child(dialog)
    dialog.confirmed.connect(apply)
    dialog.visibility_changed.connect(func():
        if not dialog.visible: dialog.queue_free())
    var scroll = ScrollContainer.new()
    dialog.add_child(scroll)
    var box = VBoxContainer.new()
    box.size_flags_horizontal = Control.SIZE_EXPAND_FILL
    box.add_theme_constant_override("separation",8)
    scroll.add_child(box)
    var line = row(box)
    picker = OptionButton.new()
    picker.size_flags_horizontal = Control.SIZE_EXPAND_FILL
    line.add_child(picker)
    for key in presets: picker.add_item(key)
    picker.fit_to_longest_item = false
    picker.allow_reselect = true
    picker.selected = -1
    picker.text = "Choose preset…"
    picker.item_selected.connect(func(i): load_spec(presets[picker.get_item_text(i)]))
    button(line,"Reverse",reverse)
    var backing = Control.new()
    backing.custom_minimum_size.y = 94
    backing.clip_contents = true
    box.add_child(backing)
    backing.draw.connect(checker.bind(backing))
    preview = TextureRect.new()
    preview.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
    backing.add_child(preview)
    preview.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
    var hint = Label.new()
    hint.text = "Click the ramp to add a stop. Drag a marker to move it."
    hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
    box.add_child(hint)
    ramp = Control.new()
    ramp.custom_minimum_size.y = 48
    box.add_child(ramp)
    ramp.draw.connect(draw_ramp)
    ramp.gui_input.connect(ramp_input)
    line = row(box)
    chip = SWATCH.instantiate()
    chip.custom_minimum_size.x = 66
    line.add_child(chip)
    chip.color_changed.connect(func():
        stops[selected][1] = chip.chip.color.to_html()
        refresh())
    position_field = field(line,"Stop")
    position_field.value_changed.connect(func(v): move_stop(v/100.0))
    remove = button(line,"Remove",func():
        stops.remove_at(selected)
        selected = maxi(0,selected-1)
        refresh())
    choices = []
    for options in [["Linear","Radial","Square","Conic"],["No repeat","Repeat","Mirror"],["Linear","Constant","Cubic"],["sRGB","Linear sRGB","OKLab"]]:
        if choices.size()%2 == 0: line = row(box)
        var opt = OptionButton.new()
        opt.tooltip_text = ["Shape","Repeat","Interpolation","Color space"][choices.size()]
        opt.size_flags_horizontal = Control.SIZE_EXPAND_FILL
        for title in options: opt.add_item(title)
        line.add_child(opt)
        opt.item_selected.connect(func(_i): refresh())
        choices.append(opt)
    fields = []
    for title in ["From X","From Y","To X","To Y"]:
        if fields.size()%2 == 0: line = row(box)
        var f = field(line,title)
        f.value_changed.connect(func(_v): refresh())
        fields.append(f)
    line = row(box)
    preset_name = LineEdit.new()
    preset_name.placeholder_text = "New preset name"
    preset_name.max_length = 40
    preset_name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
    line.add_child(preset_name)
    button(line,"Save preset",save_preset)
    load_spec(spec)
    dialog.popup_centered(Vector2i(480,565).min(Vector2i(main.get_viewport_rect().size)-Vector2i(32,72)))

func save_preset():
    var key = preset_name.text.strip_edges()
    if key.is_empty() or presets.has(key) or key.validate_filename()!=key or "=" in key:
        preset_name.clear()
        preset_name.placeholder_text = "Enter a unique, valid name"
        return
    var spec = current()
    library.set_value("custom",key,spec)
    if library.save(FILE)!=OK:
        preset_name.placeholder_text = "Could not save preset"
        preset_name.clear()
        return
    presets[key] = spec
    picker.add_item(key)
    picker.select(picker.item_count-1)
    preset_name.clear()

func load_spec(spec):
    stops = spec.points.duplicate(true)
    selected = 0
    dragging = false
    for i in 4:
        choices[i].select(int(spec.modes[i]))
        fields[i].set_value_no_signal(spec.coords[i]*100.)
    refresh()

func current():
    return {points=stops.duplicate(true), modes=choices.map(func(c): return c.selected), coords=fields.map(func(f): return f.value/100.)}

func apply():
    if overlay:
        shaders.gradient_changed(encode(current()))
    else:
        tool_spec = current()
        canvas.gradient_data = encode(tool_spec)

func reverse():
    stops.reverse()
    for stop in stops: stop[0] = 1.-stop[0]
    selected = stops.size()-1-selected
    refresh()

func move_stop(x):
    var point = stops[selected]
    point[0] = x
    stops.sort_custom(func(a,b): return a[0]<b[0])
    selected = stops.find(point)
    refresh()

func refresh():
    var spec = current()
    var tex = GradientTexture2D.new()
    tex.width = 440
    tex.height = 94
    tex.gradient = gradient(spec)
    tex.fill = int(spec.modes[0])
    tex.repeat = int(spec.modes[1])
    tex.fill_from = Vector2(spec.coords[0],spec.coords[1])
    tex.fill_to = Vector2(spec.coords[2],spec.coords[3])
    preview.texture = tex
    chip.chip.color = Color.from_string(stops[selected][1],Color.BLACK)
    position_field.set_value_no_signal(stops[selected][0]*100.)
    remove.disabled = stops.size()<=2
    choices[3].disabled = choices[2].selected==1
    ramp.queue_redraw()

func checker(ctrl):
    for y in ceili(ctrl.size.y/8):
        for x in ceili(ctrl.size.x/8):
            var shade = 0.42 if (x+y)%2 else 0.62
            ctrl.draw_rect(Rect2(x*8,y*8,8,8),Color(shade,shade,shade))

func draw_ramp():
    var g = preview.texture.gradient
    var w = int(ramp.size.x)-16
    if w<=0: return
    for i in w+1:
        for j in 3:
            var shade = 0.42 if (i/8+j)%2 else 0.62
            ramp.draw_rect(Rect2(i+8,j*8,1,8),Color(shade,shade,shade))
        ramp.draw_rect(Rect2(i+8,0,1,24),g.sample(float(i)/w))
    for i in stops.size():
        var p = Vector2(8+w*stops[i][0],33)
        ramp.draw_circle(p,8,Color.WHITE if i==selected else Color.DIM_GRAY)
        ramp.draw_circle(p,6,Color.BLACK)
        ramp.draw_circle(p,5,Color.from_string(stops[i][1],Color.BLACK))

func ramp_input(event):
    if not event is InputEventMouse: return
    var w = maxf(1,ramp.size.x-16)
    var x = clampf((event.position.x-8)/w,0,1)
    if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
        dragging = event.pressed
        if not dragging: return
        for i in stops.size():
            if absf(x-stops[i][0])*w<8:
                selected = i
                refresh()
                return
        if stops.size()>=128:
            dragging = false
            return
        selected = stops.size()
        stops.append([x,preview.texture.gradient.sample(x).to_html()])
        move_stop(x)
    elif event is InputEventMouseMotion and dragging:
        move_stop(x)
