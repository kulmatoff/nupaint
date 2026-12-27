extends Node

const PRESETS=["Rain","Snow","Fire","Explosion"]
const TYPES=["Simplex","Smooth simplex","Cellular","Perlin","Cubic value","Value"]
const PARTICLES=[
    {amount=460,radius=0.9,velocity=700,wind=-120,trail=27,softness=8,opacity=72,start_color="6195ce",end_color="ddf6ff"},
    {amount=350,radius=3.6,velocity=65,wind=12,drift=20,softness=64,start_color="9bccef",end_color="ffffff"},
    {amount=540,radius=16.,velocity=280,y=90,spread=25,lifetime=1.35,drift=29,trail=6,softness=82,opacity=96,start_color="fff58c",end_color="f12703"},
    {amount=420,radius=4.5,velocity=360,gravity=225,lifetime=1.55,trail=23,softness=45,start_color="fffbc2",end_color="ef3811"}
]
@onready var main=get_parent()
@onready var canvas=main.get_node("%PaintCanvas")
@onready var timeline=main.get_node("%Timeline")
var dialog
var settings
var form
var pages=[]
var preset_row
var particle_source=""
var pack_particles=[]
var motions=[]
var scrub
var duration=1.
var hint

func valid_defaults(values):
    if not values is Dictionary:return false
    for key in values:
        if key in ["start_color","end_color"]:
            if not values[key] is String or values[key].length()!=6 or not Color.html_is_valid(values[key]):return false
        elif key not in ["radius","amount","lifetime","opacity","seed","wind","gravity","velocity","speed","trail","softness","offset","x","y"]:return false
        elif not (values[key] is float or values[key] is int) or not is_finite(values[key]):return false
    return true

func _effect(index):
    if index<PARTICLES.size():return PARTICLES[index].duplicate()
    var motion=motions[index-PARTICLES.size()]
    var result=motion.get("defaults",{}).duplicate()
    result.motion=motion.duplicate(true)
    return result

var preview
var playing
var doc
var dims
var mode
var creating
var clock=0.
var elapsed=0.
var fields={}
var details
var timer=Timer.new()

func _ready():
    add_child(timer)
    timer.one_shot=true
    timer.timeout.connect(_preview)
    _menus.call_deferred()

func _menus():
    var tools=main.get_node("ProjectBar/ToolsMenu").get_popup()
    tools.add_separator()
    tools.add_item("Particle Layer…",72)
    tools.add_item("Generate Noise…",73)
    tools.id_pressed.connect(func(id):
        if id in [72,73]:open("P" if id==72 else "N"))
    var layers=main.get_node("%LayerMenu")
    layers.add_separator()
    layers.add_item("New Particle Layer…",55)
    layers.id_pressed.connect(func(id):
        if id==55:open("P"))

func edit_layer():
    var source=canvas.document.layer_source()
    if source.begins_with("P") or source.begins_with("N"):
        var data=JSON.parse_string(source.substr(1))
        if data is Dictionary:open(source[0],data)

func open(kind,data=null):
    if is_instance_valid(dialog):return
    timeline._stop()
    canvas.finish_interaction()
    doc=canvas.document
    dims=Vector2i(doc.document_width(),doc.document_height())
    mode=kind
    creating=data==null
    var t=doc.timeline_time()
    clock=float(t.x)/t.z
    settings=(PARTICLES[0].duplicate() if mode=="P" else {}) if creating else data.duplicate()
    if mode=="P":
        duration=maxf(1.,float(t.y)/t.z)
        motions=pack_particles.duplicate()
        if settings.has("motion"):
            if settings.motion not in motions:motions.append(settings.motion)
            settings.preset=PRESETS.size()+motions.find(settings.motion)
    dialog=ConfirmationDialog.new()
    add_child(dialog)
    dialog.title=("New Particle Layer" if creating else "Particle Layer Settings") if mode=="P" else "Generate Noise"
    dialog.ok_button_text="Add layer" if creating else "Apply"
    dialog.confirmed.connect(_apply)
    dialog.canceled.connect(_close)
    dialog.unresizable=false
    var compact=mode=="P" and main.size.x<700
    var row=VBoxContainer.new() if compact else HBoxContainer.new()
    row.add_theme_constant_override("separation",16)
    dialog.add_child(row)
    var left=VBoxContainer.new()
    left.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    row.add_child(left)
    if mode=="P":left.add_theme_constant_override("separation",8)
    var backdrop=ColorRect.new()
    backdrop.color=Color("11151c")
    backdrop.custom_minimum_size=Vector2(clampf(main.size.x*0.33,180,370),180)
    if mode=="P":
        backdrop.custom_minimum_size=Vector2(250,110 if compact else 160)
    backdrop.size_flags_vertical=Control.SIZE_EXPAND_FILL
    left.add_child(backdrop)
    preview=TextureRect.new()
    backdrop.add_child(preview)
    preview.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
    preview.expand_mode=TextureRect.EXPAND_IGNORE_SIZE
    preview.stretch_mode=TextureRect.STRETCH_KEEP_ASPECT_CENTERED
    if mode=="P":preview.gui_input.connect(_move_emitter)
    details=Label.new()
    details.add_theme_font_size_override("font_size",12)
    details.add_theme_color_override("font_color",Color("b5c8d8"))
    if mode=="P":
        var caption=HBoxContainer.new()
        left.add_child(caption)
        left.move_child(caption,0)
        var title=Label.new()
        title.text="PREVIEW"
        title.add_theme_font_size_override("font_size",12)
        title.add_theme_color_override("font_color",Color("80d9fa"))
        title.size_flags_horizontal=Control.SIZE_EXPAND_FILL
        caption.add_child(title)
        caption.add_child(details)
    else:left.add_child(details)
    var actions=HBoxContainer.new()
    left.add_child(actions)
    if mode=="P":
        playing=Button.new()
        playing.toggle_mode=true
        playing.text="Pause"
        playing.custom_minimum_size.x=62
        playing.toggled.connect(func(on):playing.text="Pause" if on else "Play")
        elapsed=0.
        playing.button_pressed=true
        actions.add_child(playing)
        var rewind=Button.new()
        rewind.text="↺"
        rewind.tooltip_text="Restart preview"
        rewind.pressed.connect(func():clock=0.;_preview())
        actions.add_child(rewind)
        scrub=HSlider.new()
        scrub.step=0.01
        scrub.size_flags_horizontal=Control.SIZE_EXPAND_FILL
        scrub.size_flags_vertical=Control.SIZE_SHRINK_CENTER
        scrub.tooltip_text="Scrub the preview without moving the project playhead"
        scrub.value_changed.connect(func(v):
            playing.button_pressed=false
            clock=v
            _preview())
        actions.add_child(scrub)
        hint=Label.new()
        hint.clip_text=true
        hint.add_theme_font_size_override("font_size",12)
        hint.add_theme_color_override("font_color",Color("a6b8c7"))
        hint.visible=not compact
        left.add_child(hint)
    pages.clear()
    if mode=="P":
        var right=VBoxContainer.new()
        right.add_theme_constant_override("separation",10)
        right.size_flags_vertical=Control.SIZE_EXPAND_FILL
        right.custom_minimum_size.x=clampf(main.size.x*0.4,296,350)
        right.custom_minimum_size.y=clampf(main.size.y-(348 if compact else 148),122,385)
        row.add_child(right)
        preset_row=_grid(right)
        var tabs=TabContainer.new()
        tabs.size_flags_vertical=Control.SIZE_EXPAND_FILL
        right.add_child(tabs)
        var card=StyleBoxFlat.new()
        card.bg_color=Color("23262c")
        card.set_corner_radius_all(6)
        card.set_content_margin_all(10)
        tabs.add_theme_stylebox_override("panel",card)
        tabs.add_theme_color_override("font_selected_color",Color("80d9fa"))
        for title in ["Emitter","Motion","Style"]:
            var scroll=ScrollContainer.new()
            scroll.name=title
            scroll.follow_focus=true
            scroll.horizontal_scroll_mode=ScrollContainer.SCROLL_MODE_DISABLED
            tabs.add_child(scroll)
            pages.append(_grid(scroll))
        var reset=Button.new()
        reset.text="Reset preset"
        reset.flat=true
        reset.tooltip_text="Restore the selected particle effect’s defaults"
        reset.pressed.connect(func():_change(int(settings.preset),"preset"))
        right.add_child(reset)
        _populate()
        var preferred=Vector2i(400,620) if compact else Vector2i(780,500)
        dialog.popup_centered(preferred.min(Vector2i(main.size)-Vector2i(40,80)))
        _preview()
        return
    var randomize_seed=Button.new()
    randomize_seed.text="Random seed"
    randomize_seed.pressed.connect(func():fields.seed.value=randi_range(0,999999))
    actions.add_child(randomize_seed)
    var scroll=ScrollContainer.new()
    scroll.custom_minimum_size=Vector2(375,clampf(main.size.y-150,120,530))
    scroll.follow_focus=true
    scroll.horizontal_scroll_mode=ScrollContainer.SCROLL_MODE_DISABLED
    row.add_child(scroll)
    form=_grid(scroll)
    _populate()
    dialog.popup_centered()
    _preview()

func _grid(parent):
    var grid=GridContainer.new()
    grid.columns=2
    grid.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    grid.add_theme_constant_override("h_separation",10)
    grid.add_theme_constant_override("v_separation",6)
    parent.add_child(grid)
    return grid

func _populate():
    for grid in ([preset_row]+pages if mode=="P" else [form]):
        for child in grid.get_children():
            grid.remove_child(child)
            child.queue_free()
    particle_source=""
    fields.clear()
    if mode=="P":
        form=preset_row
        _field("preset","Effect",0,PRESETS+motions.map(func(m):return m.name))
        fields.preset.fit_to_longest_item=false
        fields.preset.custom_minimum_size.y=34
        hint.text="Drag in the preview to position the emitter." if settings.preset>=2 else "Preview time is independent of the timeline."
        form=pages[0]
        preview.tooltip_text="Drag to position the emitter" if settings.preset>=2 else ""
        preview.mouse_default_cursor_shape=Control.CURSOR_CROSS if settings.preset>=2 else Control.CURSOR_ARROW
        _field("seed","Seed",42,[0,999999])
        _field("amount","Particles",250,[1,4000])
        _field("speed","Playback speed",1.,[0,10,0.05])
        _field("offset","Time offset (s)",0.,[-60,60,0.05])
        if settings.preset>=2:
            _field("lifetime","Lifetime (s)",2.,[0.05,60,0.05])
            _field("x","Emitter X (%)",50,[0,100])
            _field("y","Emitter Y (%)",50,[0,100])
        if settings.preset==2:_field("spread","Spread (%)",20,[0,100])
        if settings.preset==3:_field("repeat","Repeat burst",true)
        form=pages[1]
        _field("velocity","Velocity",200,[0,1600])
        _field("wind","Wind",-10 if settings.preset==2 else 0,[-1000,1000])
        _field("gravity","Gravity",0,[-1000,1000])
        if settings.preset<4:_field("drift","Drift",0,[0,200])
        if settings.preset in [2,3]:_field("turbulence","Turbulence (%)",55,[0,100])
        form=pages[2]
        if settings.preset in [2,3]:
            _field("glow","Glow (%)",45,[0,100])
            _field("smoke","Smoke (%)",65 if settings.preset==3 else 24,[0,100])
            _field("sparks","Sparks (%)",42 if settings.preset==3 else 9,[0,100])
        _field("radius","Radius",2.,[0.1,64,0.1])
        _field("trail","Trail length",0,[0,120])
        _field("softness","Softness (%)",50,[0,100])
        _field("opacity","Opacity (%)",100,[0,100])
        _field("start_color","Start color" if settings.preset>=4 else ("Hot color" if settings.preset>=2 else "Far color"),"ffffff")
        _field("end_color","End color" if settings.preset>=4 else ("Cool color" if settings.preset>=2 else "Near color"),"ffffff")
    else:
        _field("noise_type","Noise",0,TYPES)
        _field("seed","Seed",42,[0,999999])
        _field("frequency","Frequency",0.015,[0.0001,1.,0.0001])
        for axis in ["x","y"]:_field(axis,"Offset "+axis.to_upper(),0,[-100000,100000])
        _field("seamless","Seamless",false)
        if settings.seamless:_field("skirt","Seam blend",0.1,[0.01,0.5,0.01])
        _field("normalize","Normalize",true)
        _field("invert","Invert",false)
        if settings.noise_type==2:
            _field("cellular_distance_function","Distance",0,["Euclidean","Squared","Manhattan","Hybrid"])
            _field("cellular_return_type","Cell output",1,["Cell value","Distance","Second","Add","Subtract","Multiply","Divide"])
            _field("cellular_jitter","Jitter",1.,[0,1,0.01])
        _field("fractal_type","Fractal",1,["None","FBM","Ridged","Ping-pong"])
        if settings.fractal_type!=0:
            _fractal("fractal_")
            _field("fractal_weighted_strength","Weighted strength",0.,[0,1,0.01])
            if settings.fractal_type==3:_field("fractal_ping_pong_strength","Ping-pong",2.,[0,10,0.01])
        _field("domain_warp_enabled","Domain warp",false)
        if settings.domain_warp_enabled:
            _field("domain_warp_type","Warp type",0,["Simplex","Reduced","Grid"])
            _field("domain_warp_amplitude","Amplitude",30,[0,1000])
            _field("domain_warp_frequency","Warp frequency",0.05,[0.0001,1.,0.0001])
            _field("domain_warp_fractal_type","Warp fractal",1,["None","Progressive","Independent"])
            if settings.domain_warp_fractal_type!=0:_fractal("domain_warp_fractal_")
        _field("contrast","Contrast",1.,[0,8,0.01])
        _field("bias","Brightness",0.,[-1,1,0.01])
        _field("levels","Levels",256,[2,256])
        _field("low","Low color","000000ff")
        _field("high","High color","ffffffff")

func _fractal(prefix):
    _field(prefix+"octaves","Octaves",5,[1,10])
    _field(prefix+"lacunarity","Lacunarity",2.,[0.1,5,0.01])
    _field(prefix+"gain","Gain",0.5,[0,1,0.01])

func _field(key,title,initial,options=[]):
    var label=Label.new()
    label.text=title
    form.add_child(label)
    var c
    var value=settings.get(key,initial)
    if initial is bool:
        c=CheckBox.new()
        c.button_pressed=value
        c.toggled.connect(_change.bind(key))
    elif initial is String:
        c=ColorPickerButton.new()
        c.edit_alpha=mode=="N"
        c.color=Color.from_string(value,Color.WHITE)
        c.color_changed.connect(func(color):_change(color.to_html(mode=="N"),key))
    elif options[0] is String:
        c=OptionButton.new()
        for option in options:c.add_item(option)
        value=clampi(int(value),0,options.size()-1)
        c.select(value)
        c.item_selected.connect(_change.bind(key))
    else:
        c=DragField.new()
        c.min_value=options[0]
        c.max_value=options[1]
        c.step=options[2] if options.size()==3 else 1
        c.precision=step_decimals(c.step)
        c.sensitivity=c.step if c.step<1 or key in ["seed","x","y","domain_warp_amplitude"] else 0.25
        if mode=="P" and key in ["amount","velocity","wind","gravity"]:c.sensitivity=2
        c.tooltip_text="Drag to adjust. Hold Shift for fine control. Double-click to type."
        c.value=value
        value=c.value
        c.value_changed.connect(_change.bind(key))
    settings[key]=value
    c.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    fields[key]=c
    if mode=="P" and key=="seed":
        var seed_row=HBoxContainer.new()
        seed_row.size_flags_horizontal=Control.SIZE_EXPAND_FILL
        form.add_child(seed_row)
        seed_row.add_child(c)
        var roll=Button.new()
        roll.text="Roll"
        roll.tooltip_text="Choose a random seed"
        roll.pressed.connect(func():c.value=randi_range(0,999999))
        seed_row.add_child(roll)
    else:form.add_child(c)

func _change(value,key):
    if key=="preset":
        settings=_effect(int(value))
        clock=0.
    settings[key]=value
    if key in ["preset","noise_type","fractal_type","domain_warp_enabled","domain_warp_fractal_type","seamless"]:
        _rebuild.call_deferred()
    particle_source=""
    if mode=="P" and playing.button_pressed:return
    if timer.is_stopped():timer.start(0.06)

func _rebuild():
    if is_instance_valid(dialog):_populate()

func _pixels(size,time):
    if mode=="P":
        if particle_source.is_empty():particle_source=JSON.stringify(settings)
        return doc.particle_image(particle_source,size,time)
    var n=FastNoiseLite.new()
    for key in fields:
        if key in n:n.set(key,settings[key])
    var ratio=float(dims.x)/size.x
    n.frequency*=ratio
    n.domain_warp_frequency*=ratio
    n.domain_warp_amplitude/=ratio
    n.offset=Vector3(settings.x/ratio,settings.y/ratio,0.)
    var image=n.get_seamless_image(size.x,size.y,settings.invert,false,settings.skirt,settings.normalize) if settings.seamless else n.get_image(size.x,size.y,settings.invert,false,settings.normalize)
    image.convert(Image.FORMAT_L8)
    return doc.noise_colors(image.get_data(),Color(settings.low),Color(settings.high),settings.contrast,settings.bias,int(settings.levels))

func _move_emitter(event):
    if not fields.has("x") or not event is InputEventMouse:return
    if not event.button_mask&MOUSE_BUTTON_MASK_LEFT:return
    var extent=Vector2(dims)*minf(preview.size.x/dims.x,preview.size.y/dims.y)
    var point=(event.position-(preview.size-extent)*0.5)/extent
    fields.x.value=roundf(point.x*100)
    fields.y.value=roundf(point.y*100)

func _preview():
    if not is_instance_valid(dialog):return
    var size=Vector2i((Vector2(dims)*minf(1.,380./maxi(dims.x,dims.y))).round()).maxi(1)
    var pixels=_pixels(size,clock)
    var image=Image.create_from_data(size.x,size.y,false,Image.FORMAT_RGBA8,pixels)
    if preview.texture and preview.texture.get_size()==Vector2(size):preview.texture.update(image)
    else:preview.texture=ImageTexture.create_from_image(image)
    details.text="%d × %d"%[dims.x,dims.y]
    if mode=="P":
        details.text+="   ·   %.2f s"%clock
        scrub.max_value=maxf(duration,settings.get("lifetime",1.)/maxf(0.05,settings.speed))
        scrub.set_value_no_signal(fposmod(clock,scrub.max_value) if clock>scrub.max_value else clock)

func _process(delta):
    if not is_instance_valid(dialog) or not dialog.visible or mode!="P" or not playing.button_pressed:return
    elapsed+=delta
    if elapsed>=1./24:
        clock+=elapsed
        elapsed=0.
        _preview()

func _apply():
    var time=doc.timeline_time()
    var data=_pixels(dims,float(time.x)/time.z)
    var title=fields.preset.get_item_text(int(settings.preset)) if mode=="P" else "Noise"
    doc.put_art(creating,title,mode+JSON.stringify(settings),data)
    canvas.reload_document()
    main.refresh()
    _close()

func _close():
    timer.stop()
    dialog.hide()
    dialog.queue_free()
    dialog=null
    fields.clear()
