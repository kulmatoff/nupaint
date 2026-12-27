extends MarginContainer

# All editing goes through PaintDocument. This dock owns only playback and view state.
const LABEL=110
const ROW=23
const TRACKS=["Drawing","Transform","Opacity"]
const TYPES=["cel","pose","opacity","shader"]
const COLORS=[Color("77cebb"),Color("f2b96b"),Color("acacff"),Color("e791bc")]
@onready var main=get_parent()
@onready var canvas=main.get_node("%PaintCanvas")
@onready var doc=canvas.document
@onready var sidebar=main.get_node("%Sidebar")
var groups_menu=MenuButton.new()
var groups=[]
var active=-1
var loop_start=0
var loop_size=1
var body=VBoxContainer.new()
var header=HBoxContainer.new()
var properties=HBoxContainer.new()
var grid=Control.new()
var layer_label=Label.new()
var fields=[]
var wave_fields=[]
var wave_box=VBoxContainer.new()
var wave
var ease=OptionButton.new()
var direction=OptionButton.new()
var scope=OptionButton.new()
var shader_list=OptionButton.new()
var shader_field
var shader_choice=OptionButton.new()
var shader_color=ColorPickerButton.new()
var shader_directions=MenuButton.new()
var shader_key
var shader_value=0.
var shader_id=0
var discrete_shader=false
var shader_keys=PackedInt32Array()
var selected_track=0
var perspective
var context=PopupMenu.new()
var play
var fold
var onion
var fps
var length_field
var current
var blank
var duplicate_button
var key
var alpha
var reset
var ghosts=Control.new()
var textures=[]
var time=Vector3i(0,48,12)
var info=[]
var prior=[]
var playing=false
var elapsed=0.
var first=0
var pitch=22
var dragging=-1
var copying=false
var target=-1
var syncing=false
var exporting=false
var cancel_export=false
var export_button

func button(row,title,hint,action):
    var b=Button.new()
    b.text=title
    b.tooltip_text=hint
    b.focus_mode=FOCUS_NONE
    b.pressed.connect(action)
    row.add_child(b)
    return b

func number(row,title,lo,hi,action,width=52):
    var label=Label.new()
    label.text=title
    row.add_child(label)
    var n=DragField.new()
    n.min_value=lo
    n.max_value=hi
    n.step=1
    n.precision=0
    n.sensitivity=0.25
    n.tooltip_text="Drag to adjust. Double-click to type."
    row.add_child(n)
    n.custom_minimum_size=Vector2(width,28)
    n.get_child(0).add_to_group("timeline_editor")
    n.value_changed.connect(func(v):
        if not syncing:action.call(v))
    return n

func strip(parent,row):
    var sc=ScrollContainer.new()
    sc.vertical_scroll_mode=ScrollContainer.SCROLL_MODE_DISABLED
    sc.horizontal_scroll_mode=ScrollContainer.SCROLL_MODE_AUTO
    parent.add_child(sc)
    sc.add_child(row)
    row.size_flags_horizontal=SIZE_EXPAND_FILL

func _ready():
    var panel=PanelContainer.new()
    var style=sidebar.get_node("Column/LayerCard").get_theme_stylebox("panel")
    panel.add_theme_stylebox_override("panel",style)
    add_theme_constant_override("margin_bottom",8)
    mouse_filter=MOUSE_FILTER_IGNORE
    add_child(panel)
    var box=VBoxContainer.new()
    panel.add_child(box)
    strip(box,header)
    fold=Button.new()
    fold.text="Timeline"
    fold.tooltip_text="Show or hide animation tracks"
    fold.focus_mode=FOCUS_NONE
    fold.toggle_mode=true
    fold.custom_minimum_size=Vector2(54,28)
    fold.add_theme_font_size_override("font_size",13)
    fold.add_theme_color_override("font_pressed_color",Color("64dbff"))
    var pressed_style=StyleBoxFlat.new()
    pressed_style.bg_color=Color("234856")
    pressed_style.set_corner_radius_all(4)
    for state in ["pressed","hover_pressed"]:fold.add_theme_stylebox_override(state,pressed_style)
    fold.pressed.connect(_toggle)
    _attach_toggle.call_deferred()
    button(header,"|<","First frame",func():seek(0))
    button(header,"<","Previous frame",func():seek(time.x-1))
    play=button(header,"Play","Loop playback",_play)
    button(header,">","Next frame",func():seek(time.x+1))
    header.add_child(groups_menu)
    groups_menu.text="Groups ▾"
    groups_menu.focus_mode=FOCUS_NONE
    groups_menu.about_to_popup.connect(_groups_popup)
    groups_menu.get_popup().id_pressed.connect(_group_action)
    current=number(header,"Frame",1,600,func(v):seek(int(v)-1))
    length_field=number(header,"of",1,600,func(v):edit("length",int(v)))
    fps=number(header,"FPS",1,60,func(v):edit("fps",int(v)))
    layer_label.size_flags_horizontal=SIZE_EXPAND_FILL
    layer_label.horizontal_alignment=HORIZONTAL_ALIGNMENT_RIGHT
    layer_label.text_overrun_behavior=TextServer.OVERRUN_TRIM_ELLIPSIS
    layer_label.modulate=COLORS[0]
    header.add_child(layer_label)
    box.add_child(body)
    var actions=HBoxContainer.new()
    strip(body,actions)
    blank=button(actions,"Blank","Start an empty drawing here. The previous drawing holds until this frame.",func():edit("blank"))
    duplicate_button=button(actions,"Duplicate","Start an independent copy of the held drawing here",func():edit("duplicate"))
    onion=button(actions,"Onion","Show previous and next drawings",_ghosts)
    onion.toggle_mode=true
    key=button(actions,"+ Transform","Key the current transform. Later changes create keys automatically.",func():edit("key"))
    alpha=button(actions,"+ Opacity","Key the layer opacity. Later changes create keys automatically.",func():edit("opacity"))
    perspective=button(actions,"Perspective","Toggle live perspective preview for Smart Objects and editable artwork.",_preview)
    perspective.toggle_mode=true
    perspective.button_pressed=true
    add_child(context)
    context.add_item("Reset perspective",0)
    context.add_check_item("Preview perspective",1)
    context.add_separator()
    context.add_item("Flip H",2)
    context.add_item("Flip V",3)
    context.id_pressed.connect(_context_action)
    canvas.gui_input.connect(_canvas_input)
    wave=button(actions,"Wave","Add repeating movement on top of transform keys",func():wave_box.visible=wave.button_pressed)
    wave.toggle_mode=true
    export_button=button(actions,"Export PNGs","Render the playback range into a new folder",_choose_export)
    var curves=HBoxContainer.new()
    strip(body,curves)
    for menu in [scope,ease,direction,shader_list]:
        menu.focus_mode=FOCUS_NONE
        curves.add_child(menu)
    for title in ["Linear","Ease in/out","Hold","Sine","Quint","Quart","Quad","Expo","Elastic","Cubic","Circ","Bounce","Back","Spring"]:ease.add_item(title)
    for title in ["In","Out","In/out","Out/in"]:direction.add_item(title)
    direction.select(2)
    ease.tooltip_text="Transition from the selected key to the next key"
    scope.tooltip_text="Choose a key on this frame or the default for unassigned segments"
    scope.item_selected.connect(func(i):
        selected_track=scope.get_item_id(i)
        _show_curve()
        grid.queue_redraw())
    ease.item_selected.connect(_change_curve)
    direction.item_selected.connect(_change_curve)
    shader_field=number(curves,"",0,100,_set_shader,86)
    shader_choice.focus_mode=FOCUS_NONE
    shader_choice.item_selected.connect(_set_shader)
    curves.add_child(shader_choice)
    shader_directions.focus_mode=FOCUS_NONE
    shader_directions.text="Directions ▾"
    curves.add_child(shader_directions)
    var popup=shader_directions.get_popup()
    popup.hide_on_checkable_item_selection=false
    var labels=["Top left","Top","Top right","Left","","Right","Bottom left","Bottom","Bottom right"]
    for i in labels.size():
        if i!=4:popup.add_check_item(labels[i],i)
    popup.id_pressed.connect(func(i):_set_shader(int(shader_value) ^ (1<<i)))
    shader_color.focus_mode=FOCUS_NONE
    shader_color.edit_alpha=false
    shader_color.custom_minimum_size.x=65
    shader_color.popup_closed.connect(func():if shader_id==19 and (shader_color.color.to_rgba32()>>8)!=int(shader_value):_set_shader((shader_color.color.to_rgba32()>>8)))
    curves.add_child(shader_color)
    shader_key=button(curves,"◇","Add or remove a shader key at this frame",_toggle_shader)
    shader_key.modulate=COLORS[3]
    shader_list.tooltip_text="Choose an enabled parameter. Editing its value adds a key on this frame."
    shader_list.item_selected.connect(func(i):
        shader_id=shader_list.get_item_id(i)
        selected_track=shader_id
        _sync())
    grid.custom_minimum_size.y=ROW*4
    grid.mouse_default_cursor_shape=Control.CURSOR_POINTING_HAND
    grid.tooltip_text="Drag the ruler to scrub. Drag a key to move it. Ctrl-drag to duplicate. Right-click to delete. Scroll to pan, Ctrl+scroll to zoom."
    grid.draw.connect(_draw_grid)
    grid.gui_input.connect(_grid_input)
    grid.clip_contents=true
    body.add_child(grid)
    strip(body,properties)
    for title in ["X","Y","W %","H %","Angle"]:
        var n=number(properties,title,-100000,100000,_pose,68)
        n.step=0.1
        n.precision=1
        fields.append(n)
    fields.append(number(properties,"Alpha %",0,100,_opacity))
    reset=button(properties,"Reset","Restore the original transform at this frame",func():edit("reset"))
    body.add_child(wave_box)
    var row=HBoxContainer.new()
    strip(wave_box,row)
    for title in ["X px","Y px","Angle","Period (frames)","Phase °"]:
        wave_fields.append(number(row,title,1 if title.begins_with("Period") else -10000,10000,_wave,62))
    button(row,"Clear wave","Remove the repeating motion and preserve all keys",func():edit("wave",0,PackedFloat32Array([0,0,0,24,0])))
    wave_box.hide()
    canvas.add_child(ghosts)
    ghosts.mouse_filter=MOUSE_FILTER_IGNORE
    ghosts.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
    ghosts.draw.connect(_draw_ghosts)
    hide()
    body.hide()
    minimum_size_changed.connect(_fit_panel)
    visibility_changed.connect(_fit_panel)
    sidebar.resized.connect(_margin)
    _margin.call_deferred()

func _canvas_input(e):
    if e is InputEventMouseButton and e.button_index==MOUSE_BUTTON_RIGHT and e.pressed and canvas.transforming():
        context.set_item_checked(1,perspective.button_pressed)
        context.position=Vector2i(canvas.get_screen_position()+e.position)
        context.popup()
        canvas.accept_event()

func _context_action(id):
    if id in [2,3]:canvas.flip_transform(id==2)
    elif id==0:canvas.reset_perspective()
    else:
        perspective.button_pressed=not perspective.button_pressed
        _preview()

func _preview():
    canvas.set_perspective_preview(perspective.button_pressed)

func _change_curve(_i):
    var curve= ease.selected if ease.selected<3 else 3+(ease.selected-3)*4+direction.selected
    edit("ease",curve,PackedFloat32Array([selected_track]))

func _show_curve():
    ease.disabled=selected_track>2 and discrete_shader
    var code=2 if ease.disabled else doc.key_curve(selected_track)
    ease.select(code if code<3 else 3+(code-3)/4)
    direction.disabled=code<3
    if code>=3:direction.select((code-3)%4)

func _channels():
    var channels=doc.timeline_properties()
    if not channels:
        for field in [shader_field,shader_choice,shader_color,shader_directions]:field.hide()
    shader_key.visible=not channels.is_empty()
    shader_list.visible=not channels.is_empty()
    shader_list.clear()
    shader_keys=PackedInt32Array()
    for channel in channels:shader_list.add_item(channel[1],channel[0])
    if channels:
        var index=shader_list.get_item_index(shader_id)
        if index<0:
            index=0
            for j in channels.size():
                if not channels[j][2].is_empty():
                    index=j
                    break
        shader_list.select(index)
        shader_id=channels[index][0]
        shader_keys=channels[index][2]
        var ch=channels[index]
        discrete_shader=ch[3]
        shader_value=ch[6]
        shader_key.text="◆" if time.x in shader_keys else "◇"
        shader_directions.visible=shader_id==21
        shader_color.visible=shader_id==19
        shader_choice.visible=not ch[7].is_empty()
        shader_field.visible=not (shader_directions.visible or shader_color.visible or shader_choice.visible)
        if shader_id==21:
            var popup=shader_directions.get_popup()
            for i in popup.item_count:
                popup.set_item_checked(i,bool(int(shader_value)&(1<<popup.get_item_id(i))))
        elif shader_id==19:
            shader_color.color=Color.hex((int(shader_value)<<8)|255)
        elif ch[7].size():
            shader_choice.clear()
            for item in ch[7]:shader_choice.add_item(item)
            shader_choice.select(roundi(shader_value))
        else:
            shader_field.min_value=ch[4]
            shader_field.max_value=ch[5]
            shader_field.precision=0 if discrete_shader or shader_id<24 else 2
            shader_field.step=1 if shader_field.precision==0 else 0.01
            shader_field.value=shader_value
    else:shader_id=0
    grid.custom_minimum_size.y=ROW*(5 if channels else 4)
    scope.clear()
    scope.add_item("Layer default",0)
    for id in [1,2,shader_id]:
        if id>0 and doc.key_curve(id)>=0:
            var title=TRACKS[id] if id<3 else "Shader"
            scope.add_item("%s key · %d"%[title,time.x+1],id)
    if scope.get_item_index(selected_track)<0:selected_track=0
    scope.select(scope.get_item_index(selected_track))
    _show_curve()

func _set_shader(v):
    if syncing or not shader_id:return
    selected_track=shader_id
    edit("shader",shader_id,PackedFloat32Array([v]))

func _toggle_shader():
    if time.x in shader_keys:edit("delete_shader",shader_id)
    else:_set_shader(shader_value)

func _attach_toggle():
    main.add_child(fold)
    fold.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
    fold.offset_left=8
    fold.offset_right=80
    fold.offset_top=-36
    fold.offset_bottom=-8
    _fit_panel()

func _fit_panel():
    offset_top=-get_combined_minimum_size().y
    canvas.set_meta("timeline_height",-offset_top if visible else 36.)
    canvas.queue_redraw()

func _margin():
    add_theme_constant_override("margin_right",int(sidebar.size.x))
    add_theme_constant_override("margin_left",88)
    _fit_panel()

func _toggle():
    body.visible=not body.visible
    visible=body.visible
    fold.set_pressed_no_signal(visible)
    if not visible:_stop()
    elif doc and doc.layer_count():_sync()
    _ghosts()
    prior.clear()

func _stop():
    if playing:
        playing=false
        play.text="Play"
        main.refresh.call_deferred()
        prior.clear()

func _play():
    if playing:
        _stop()
        return
    canvas.finish_interaction()
    _sync()
    loop_start=0
    loop_size=time.y
    if groups:
        if active<0:
            var next=groups[0]
            for g in groups:
                if g[1]>time.x:
                    next=g
                    break
            seek(next[1])
        loop_start=groups[active][1]
        loop_size=groups[active][2]-loop_start+1
    elapsed=0.
    playing=true
    play.text="Pause"
    textures.clear()
    ghosts.queue_redraw()

func _input(e):
    if playing and e is InputEventMouseButton and e.pressed and not play.get_global_rect().has_point(e.position):_stop()

func _unhandled_key_input(e):
    if not body.visible or main.has_meta("editing_art") or canvas.transforming():return
    if not e.pressed or e.ctrl_pressed or e.alt_pressed or e.shift_pressed:return
    var focus=get_viewport().gui_get_focus_owner()
    if focus is LineEdit or focus is TextEdit:return
    if e.keycode in [KEY_LEFT,KEY_RIGHT]:
        seek(time.x+(-1 if e.keycode==KEY_LEFT else 1))
        get_viewport().set_input_as_handled()

func _process(delta):
    if not doc or doc.layer_count()==0:return
    if main.has_meta("editing_art") and not playing:return
    var session=main.project_session()
    if playing and (canvas.transforming() or main.has_meta("editing_art") or (prior and prior[0]!=session)): _stop()
    time=doc.timeline_time()
    if playing:
        elapsed+=delta*time.z
        var steps=int(elapsed)
        if steps>0:
            elapsed-=steps
            _seek(loop_start+(time.x-loop_start+steps)%loop_size)
    if not visible:return
    var stamp=[session,doc.preview_revision(),doc.selected_layer(),time,doc.layer_opacity()]
    if stamp!=prior:
        prior=stamp
        _sync()
    if textures:ghosts.queue_redraw()

func _sync():
    syncing=true
    info=doc.timeline_info()
    time=doc.timeline_time()
    groups=doc.frame_groups()
    active=-1
    for i in groups.size():
        if time.x>=groups[i][1] and time.x<=groups[i][2]:
            active=i
            break
    groups_menu.text="Groups ▾" if active<0 else "%s ▾"%groups[active][0].left(14)
    groups_menu.tooltip_text="Create and manage frame groups" if active<0 else "%s • Frames %d–%d"%_group_label(active)
    current.max_value=time.y
    current.value=time.x+1
    length_field.value=time.y
    fps.value=time.z
    layer_label.text=doc.layer_name(doc.selected_layer())
    _channels()
    blank.text="Start" if time.x==0 else "Blank"
    blank.tooltip_text="Keep this drawing as the first cel" if time.x==0 else "Start an empty drawing here"
    blank.disabled=info[6] or not info[7] or time.x in info[0]
    duplicate_button.disabled=blank.disabled or time.x==0
    key.disabled=info[6] or time.x in info[1]
    alpha.disabled=time.x in info[2]
    reset.disabled=info[6]
    wave.disabled=info[6]
    wave_box.visible=wave.button_pressed and not info[6]
    wave.text="Wave •" if info[8][0] or info[8][1] or info[8][2] else "Wave"
    for i in wave_fields.size():wave_fields[i].value=info[8][i]
    var pose=info[3]
    var values=[pose[0],pose[1],pose[2]*100,pose[3]*100,rad_to_deg(pose[4]),info[4]*100]
    for i in fields.size():
        fields[i].mouse_filter=Control.MOUSE_FILTER_IGNORE if info[6] and i!=5 else Control.MOUSE_FILTER_STOP
        fields[i].value=values[i]
    syncing=false
    if time.x<first or time.x>=first+_columns():first=clampi(time.x-_columns()/2,0,maxi(0,time.y-_columns()))
    grid.queue_redraw()
    _ghosts()

func _seek(f):
    doc.timeline_seek(clampi(f,0,time.y-1))
    time=doc.timeline_time()
    canvas.reload_document()
    canvas.queue_redraw()

func seek(f):
    _stop()
    canvas.finish_interaction()
    _seek(f)
    _sync()
    main.refresh.call_deferred()

func edit(action,value=0,values=PackedFloat32Array()):
    _stop()
    canvas.finish_interaction()
    doc.timeline_edit(action,value,values)
    if action=="key":selected_track=1
    if action=="opacity":selected_track=2
    canvas.reload_document()
    canvas.queue_redraw()
    _sync()
    main.refresh.call_deferred()

func _wave(_v):
    edit("wave",0,PackedFloat32Array(wave_fields.map(func(n):return n.value)))

func _pose(_v):
    edit("pose",0,PackedFloat32Array([fields[0].value,fields[1].value,fields[2].value/100.,fields[3].value/100.,deg_to_rad(fields[4].value)]))

func _opacity(v):
    _stop()
    canvas.finish_interaction()
    doc.set_layer_opacity(v/100.)
    canvas.reload_document()
    main.refresh.call_deferred()

func _columns():
    return maxi(1,int((grid.size.x-LABEL)/pitch))

func _grid_input(e):
    if not info or not e is InputEventMouse:return
    var f=clampi(first+floori((e.position.x-LABEL)/pitch),0,time.y-1)
    if e is InputEventMouseMotion:
        if dragging>=0:
            target=f
            grid.queue_redraw()
        elif e.button_mask&MOUSE_BUTTON_MASK_LEFT and time.x!=f:seek(f)
        return
    if not e is InputEventMouseButton:return
    if not e.pressed:
        if dragging>=0 and f!=time.x:edit("move_"+TYPES[dragging],f,PackedFloat32Array([shader_id,int(copying or e.ctrl_pressed)]))
        dragging=-1
        grid.queue_redraw()
        return
    if e.button_index in [MOUSE_BUTTON_WHEEL_UP,MOUSE_BUTTON_WHEEL_DOWN]:
        var dir=1 if e.button_index==MOUSE_BUTTON_WHEEL_DOWN else -1
        if e.ctrl_pressed:
            pitch=clampi(pitch-dir*3,10,54)
            first=f-floori((e.position.x-LABEL)/pitch)
        else:first+=dir*4
        first=clampi(first,0,maxi(0,time.y-_columns()))
        grid.queue_redraw()
        return
    if e.position.x<LABEL or first+floori((e.position.x-LABEL)/pitch)>=time.y:return
    var row=floori(e.position.y/ROW)-1
    selected_track=shader_id if row==3 else maxi(0,row)
    seek(f)
    if row<0 or row>3:return
    if row==0 and e.button_index==MOUSE_BUTTON_LEFT and e.ctrl_pressed and not info[0].is_empty():
        copying=true
        dragging=row
        target=f
    elif f in (shader_keys if row==3 else info[row]):
        if e.button_index==MOUSE_BUTTON_RIGHT:edit("delete_"+TYPES[row],shader_id)
        elif e.button_index==MOUSE_BUTTON_LEFT:
            copying=e.ctrl_pressed
            dragging=row
            target=f
    elif e.double_click and row==3:_set_shader(shader_value)
    elif e.double_click and row<3:edit(["duplicate","key","opacity"][row])

func _draw_grid():
    if not info:return
    var font=get_theme_default_font()
    grid.draw_rect(Rect2(Vector2.ZERO,grid.size),Color("191b20"))
    for j in 3:
        grid.draw_string(font,Vector2(7,ROW*(j+2)-6),TRACKS[j],HORIZONTAL_ALIGNMENT_LEFT,-1,13,COLORS[j])
    if shader_id:
        grid.draw_string(font,Vector2(7,ROW*5-6),"Shader",HORIZONTAL_ALIGNMENT_LEFT,-1,13,COLORS[3])
    grid.draw_string(font,Vector2(7,16),"FRAME",HORIZONTAL_ALIGNMENT_LEFT,-1,11,Color("929baa"))
    for f in range(first,mini(time.y,first+_columns()+1)):
        var x=LABEL+(f-first)*pitch
        var mid=x+pitch*0.5
        if f%time.z==0:grid.draw_rect(Rect2(x,0,pitch,grid.size.y),Color("30353e"))
        if f==time.x:grid.draw_rect(Rect2(x,0,pitch,grid.size.y),Color("42566c"))
        for i in groups.size():
            var g=groups[i]
            if f<g[1]:break
            if f<=g[2]:
                grid.draw_rect(Rect2(x,0,pitch-(2 if f==g[2] else 0),3),COLORS[0] if active==i else Color("707f99"))
                break
        if f==0 or (f+1)%(10 if pitch<18 else 5)==0:
            grid.draw_string(font,Vector2(mid-14,16),str(f+1),HORIZONTAL_ALIGNMENT_CENTER,28,11,Color("c6cbd4"))
        for j in (4 if shader_id else 3):
            var y=ROW*(j+1)
            grid.draw_rect(Rect2(x,y,pitch,ROW),Color("343942"),false)
            var keys=shader_keys if j==3 else info[j]
            if selected_track!=0 and selected_track==(shader_id if j==3 else j) and f==time.x:
                grid.draw_rect(Rect2(x+1,y+1,pitch-2,ROW-2),Color.WHITE,false,1)
            if keys and f>=keys[0] and (j==0 or f<=keys[-1]):
                grid.draw_rect(Rect2(x,y+4,pitch,ROW-8),Color(COLORS[j],0.15))
            if f in keys or (dragging==j and target==f):
                var p=Vector2(mid,y+ROW*0.5)
                if j==0:grid.draw_circle(p,4,COLORS[j])
                else:grid.draw_colored_polygon(PackedVector2Array([p+Vector2.UP*6,p+Vector2.RIGHT*5,p+Vector2.DOWN*6,p+Vector2.LEFT*5]),COLORS[j])
        if f==time.x:grid.draw_rect(Rect2(x,0,pitch,grid.size.y),Color("88bcf7"),false,1)

func _ghosts():
    textures.clear()
    if onion.button_pressed and not playing and body.visible:
        for dir in [-1,1]:
            var pixels=doc.onion_pixels(dir)
            if pixels.size():
                var image=Image.create_from_data(doc.document_width(),doc.document_height(),false,Image.FORMAT_RGBA8,pixels)
                textures.append([ImageTexture.create_from_image(image),dir])
    ghosts.queue_redraw()

func _draw_ghosts():
    if not textures:return
    var a=canvas.screen_point(Vector2.ZERO)
    var b=canvas.screen_point(Vector2(doc.document_width(),doc.document_height()))
    for pair in textures:
        ghosts.draw_texture_rect(pair[0],Rect2(a,b-a),false,Color(1,1,1,0.28))

func _choose_export():
    if exporting:
        cancel_export=true
        return
    _stop()
    canvas.finish_interaction()
    var dialog=FileDialog.new()
    dialog.use_native_dialog=true
    dialog.access=FileDialog.ACCESS_FILESYSTEM
    dialog.file_mode=FileDialog.FILE_MODE_OPEN_DIR
    dialog.title="Choose parent folder for PNG sequence"
    add_child(dialog)
    dialog.dir_selected.connect(_export)
    dialog.dir_selected.connect(func(_path):dialog.queue_free())
    dialog.canceled.connect(dialog.queue_free)
    dialog.popup_centered_clamped(Vector2i(760,500),0.8)

func _export(path):
    if exporting:return ""
    exporting=true
    cancel_export=false
    var snapshot=doc.timeline_snapshot()
    var timing=snapshot.timeline_time()
    var folder=path.path_join("Frames_%dfps_%d"%[timing.z,Time.get_ticks_usec()])
    var error=DirAccess.make_dir_absolute(folder)
    var count=0
    for i in timing.y:
        if error!=OK or cancel_export:break
        snapshot.timeline_seek(i)
        var image=Image.create_from_data(snapshot.document_width(),snapshot.document_height(),false,Image.FORMAT_RGBA8,snapshot.flatten())
        error=image.save_png(folder.path_join("frame_%04d.png"%(i+1)))
        if error==OK:count+=1
        export_button.text="Cancel %d/%d"%[count,timing.y]
        await get_tree().process_frame
    exporting=false
    export_button.text="Export PNGs"
    var notice=AcceptDialog.new()
    add_child(notice)
    notice.title="Export complete" if count==timing.y else "Export stopped"
    notice.dialog_text="Saved %d frames in %s"%[count,folder]
    if error!=OK:notice.dialog_text+="\n"+error_string(error)
    notice.visibility_changed.connect(func():
        if not notice.visible:notice.queue_free())
    notice.popup_centered()
    return folder

func export_as(index):
    _stop()
    canvas.finish_interaction()
    if index==0:main.file_menu_action(1)
    elif index==1:_choose_export()
    elif index==5:
        var sheet=preload("res://scenes/sprite_sheet.gd").new()
        add_child(sheet)
        sheet.setup(doc)
    else:
        var dialog=load("res://scenes/animation_export.gd").new()
        add_child(dialog)
        dialog.setup(doc,["gif","mp4","webm"][index-2])

func _group_label(i):
    var g=groups[i]
    return [g[0],g[1]+1,g[2]+1]

func _groups_popup():
    _stop()
    canvas.finish_interaction()
    _sync()
    var menu=groups_menu.get_popup()
    menu.clear()
    menu.add_item("New group…",0)
    if active>=0:
        menu.add_item("Edit current group…",1)
        menu.add_item("Ungroup (keep frames)",2)
    if groups:menu.add_separator()
    for i in groups.size():
        menu.add_check_item("%s   %d–%d"%_group_label(i),3+i)
        menu.set_item_checked(menu.item_count-1,i==active)

func _group_action(id):
    if id>=3:
        seek(groups[id-3][1])
        return
    if id==2:
        doc.remove_frame_group(active)
        seek(time.x)
        return
    var index=active if id==1 else -1
    var start=time.x
    if index<0 and active>=0:
        start=groups[active][2]+1
        for g in groups:
            if start==g[1]:start=g[2]+1
        if start>=time.y:
            start=0
            for g in groups:
                if start==g[1]:start=g[2]+1
    var last=time.y-1
    for g in groups:
        if g[1]>start:
            last=g[1]-1
            break
    var dialog=ConfirmationDialog.new()
    dialog.title="Edit frame group" if index>=0 else "New frame group"
    dialog.dialog_hide_on_ok=false
    dialog.ok_button_text="Save" if index>=0 else "Create"
    add_child(dialog)
    var box=VBoxContainer.new()
    dialog.add_child(box)
    var title_edit=LineEdit.new()
    title_edit.max_length=48
    title_edit.placeholder_text="Group name"
    title_edit.text=groups[index][0] if index>=0 else "Group %d"%(groups.size()+1)
    box.add_child(title_edit)
    var row=HBoxContainer.new()
    box.add_child(row)
    var a=number(row,"First frame",1,time.y,func(_v):pass,72)
    var b=number(row,"Last frame",1,time.y,func(_v):pass,72)
    a.value=groups[index][1]+1 if index>=0 else mini(time.y,start+1)
    b.value=groups[index][2]+1 if index>=0 else last+1
    var hint=Label.new()
    box.add_child(hint)
    hint.text="Ranges include both frames and cannot overlap."
    if start>=time.y:
        hint.text="Edit a group or extend the timeline to free frames."
        dialog.get_ok_button().disabled=true
    dialog.confirmed.connect(func():
        if doc.set_frame_group(index,title_edit.text,int(a.value)-1,int(b.value)-1):
            seek(int(a.value)-1)
            dialog.hide()
        else:
            hint.text="Enter a name and a valid, unused frame range.")
    dialog.visibility_changed.connect(func():
        if not dialog.visible:dialog.queue_free())
    dialog.popup_centered(Vector2i(380,140))
    title_edit.grab_focus()
    title_edit.select_all()
