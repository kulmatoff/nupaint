extends ConfirmationDialog

const Encoder=preload("res://scenes/animation_encoder.gd")
var doc
var ext
var controls={}
var form=GridContainer.new()
var status=RichTextLabel.new()
var scroll=ScrollContainer.new()
var advanced
var busy=false
var stopped=false
var export_job
var defaults={}
var restore

func field(id,title,widget,hint=""):
    var label=Label.new()
    label.text=title
    label.tooltip_text=hint
    form.add_child(label)
    form.add_child(widget)
    widget.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    widget.tooltip_text=hint
    controls[id]=widget
    return widget

func number(id,title,value,lo,hi,hint=""):
    var n=DragField.new()
    n.precision=0
    n.step=1
    n.sensitivity=1
    n.min_value=lo
    n.max_value=hi
    n.value=value
    return field(id,title,n,hint)

func choice(id,title,items,index=0):
    var menu=OptionButton.new()
    for item in items:menu.add_item(item)
    menu.select(index)
    return field(id,title,menu)

func flag(id,title,value,hint=""):
    var check=CheckBox.new()
    check.button_pressed=value
    return field(id,title,check,hint)

func _pair(first,second,title,separator):
    # Keep both numeric controls registered so export and keyboard edits stay identical.
    var label=first.get_parent().get_child(first.get_index()-1)
    var extra=second.get_parent().get_child(second.get_index()-1)
    label.text=title
    form.remove_child(extra)
    extra.queue_free()
    var row=HBoxContainer.new()
    form.add_child(row)
    first.reparent(row)
    var divider=Label.new()
    divider.text=separator
    row.add_child(divider)
    second.reparent(row)
    row.size_flags_horizontal=Control.SIZE_EXPAND_FILL

func _grid():
    form.columns=2
    form.add_theme_constant_override("h_separation",18)
    form.size_flags_horizontal=Control.SIZE_EXPAND_FILL

func setup(document,format_name):
    doc=document
    ext=format_name
    title="Export "+ext.to_upper()
    ok_button_text="Save as…"
    dialog_hide_on_ok=false
    exclusive=true
    var box=VBoxContainer.new()
    add_child(box)
    var available=get_tree().root.size
    var content_width=clampi(available.x-48,180,460)
    var column=VBoxContainer.new()
    column.size_flags_horizontal=Control.SIZE_EXPAND_FILL
    column.add_theme_constant_override("separation",8)
    box.add_child(scroll)
    var preferred_height=370
    scroll.custom_minimum_size=Vector2(content_width,clampi(available.y-184,60,preferred_height))
    scroll.follow_focus=true
    scroll.size_flags_vertical=Control.SIZE_EXPAND_FILL
    scroll.add_child(column)
    restore=Button.new()
    restore.text="Restore Defaults"
    restore.flat=true
    restore.size_flags_horizontal=Control.SIZE_SHRINK_END
    restore.tooltip_text="Reset this project's "+ext.to_upper()+" export settings"
    restore.pressed.connect(_restore_defaults)
    column.add_child(restore)
    column.add_child(form)
    _grid()
    box.add_child(status)
    # Bound wrapping before the first layout. An auto-sized Label initially
    # measures at one pixel wide and can force the dialog thousands of pixels tall.
    status.custom_minimum_size=Vector2(content_width,56)
    status.selection_enabled=true
    status.autowrap_mode=TextServer.AUTOWRAP_WORD_SMART
    var time=doc.timeline_time()
    number("first","First frame",1,1,time.y)
    number("last","Last frame",time.y,1,time.y)
    if ext=="gif":_pair(controls.first,controls.last,"Frames","to")
    number("fps","Playback FPS",time.z,1,60,"Changes playback speed. Each drawing is rendered once per timeline frame.")
    choice("order","Playback",["Forward","Reverse","Ping-pong"])
    var w=doc.document_width()
    var h=doc.document_height()
    var width=number("width","Width",w,1,16384)
    var height=number("height","Height",h,1,16384)
    if ext=="gif":_pair(width,height,"Size (px)","×")
    var lock=flag("lock","Lock aspect ratio",true)
    width.value_changed.connect(func(v):
        if lock.button_pressed:height.set_value_no_signal(round(v*h/w)))
    height.value_changed.connect(func(v):
        if lock.button_pressed:width.set_value_no_signal(round(v*w/h)))
    if ext=="gif":
        flag("transparent","Keep transparency",true)
        number("loop","Loop count",0,-1,65535,"−1 plays once, 0 repeats forever, positive values set the repeat count.")
        advanced=Button.new()
        advanced.toggle_mode=true
        advanced.text="▸  Advanced"
        advanced.alignment=HORIZONTAL_ALIGNMENT_LEFT
        column.add_child(advanced)
        form=GridContainer.new()
        _grid()
        form.hide()
        column.add_child(form)
        advanced.toggled.connect(func(open):
            advanced.text="▾  Advanced" if open else "▸  Advanced"
            form.visible=open
            if open:scroll.ensure_control_visible.call_deferred(controls.scale))
    choice("scale","Resampling",["Lanczos","Nearest • pixel art","Bicubic","Bilinear","Area"])
    var matte=field("matte","Background",ColorPickerButton.new(),"Used when transparency is off")
    matte.color=Color.WHITE
    matte.edit_alpha=false
    if ext=="gif":
        number("threshold","Alpha threshold",128,0,255,"Pixels below this alpha become transparent.")
        number("colors","Palette size",256,3,256,"Transparency uses one palette entry.")
        choice("palette","Palette sampling",["Whole animation","Changed pixels","Per frame"])
        choice("dither","Dithering",["None","Bayer","Heckbert","Floyd–Steinberg","Sierra 2","Sierra Lite","Sierra 3","Burkes","Atkinson"],5)
        number("bayer","Bayer scale",2,0,5)
        flag("diff","Dither changed area only",false)
        flag("offset","Crop unchanged edges",true)
        flag("delta","Transparent differences",true)
        flag("global","Write global palette",true)
        number("delay","Final delay (1/100 s)",-1,-1,65535,"−1 uses the previous delay.")
        controls.dither.item_selected.connect(func(i):_enable(controls.bayer,i==1))
        matte.disabled=true
        controls.transparent.toggled.connect(func(v):
            controls.colors.min_value=3 if v else 2
            _enable(controls.threshold,v)
            matte.disabled=v)
    else:
        number("crf","Quality (lower is better)",18 if ext=="mp4" else 30,0,51 if ext=="mp4" else 63)
        if ext=="mp4":choice("preset","H.264 preset",["ultrafast","fast","medium","slow","veryslow"],2)
        else:number("speed","VP9 speed",3,0,5)
        status.text="Opaque video • odd dimensions are padded to even sizes."
    defaults=_values()
    var stored=_settings().get(ext,{})
    _apply(stored if stored is Dictionary else {})
    if ext=="gif":
        controls.first.value_changed.connect(_validate_range)
        controls.last.value_changed.connect(_validate_range)
    confirmed.connect(_choose)
    canceled.connect(func():
        stopped=true
        if busy:export_job.stopped=true
        else:queue_free())
    popup_centered()

func _values():
    var values={}
    for id in controls:
        var c=controls[id]
        if c is DragField:values[id]=int(c.value)
        elif c is CheckBox:values[id]=c.button_pressed
        elif c is OptionButton:values[id]=c.selected
        else:values[id]=c.color
    return values

func _settings():
    if doc.export_settings.is_empty():return {}
    var parsed=JSON.parse_string(doc.export_settings)
    return parsed if parsed is Dictionary else {}

func _save_settings(values):
    var settings=_settings()
    if values.is_empty():settings.erase(ext)
    else:
        var stored=values.duplicate()
        stored.matte=values.matte.to_html()
        settings[ext]=stored
    doc.export_settings="" if settings.is_empty() else JSON.stringify(settings)

func _enable(field,enabled):
    field.mouse_filter=Control.MOUSE_FILTER_STOP if enabled else Control.MOUSE_FILTER_IGNORE
    field.modulate.a=1. if enabled else 0.45

func _apply(stored):
    if ext=="gif":controls.colors.min_value=2
    for id in controls:
        var c=controls[id]
        var v=stored.get(id,defaults[id])
        if c is DragField:
            c.cancel_editing()
            c.set_value_no_signal(v if v is float or v is int else defaults[id])
        elif c is CheckBox:c.set_pressed_no_signal(v if v is bool else defaults[id])
        elif c is OptionButton:
            c.select(int(v) if (v is int or v is float) and v>=0 and v<c.item_count else defaults[id])
        else:c.color=Color.from_string(v,defaults[id]) if v is String else defaults[id]
    if ext=="gif":
        controls.colors.min_value=3 if controls.transparent.button_pressed else 2
        controls.matte.disabled=controls.transparent.button_pressed
        _enable(controls.threshold,controls.transparent.button_pressed)
        _enable(controls.bayer,controls.dither.selected==1)
        _validate_range()

func _restore_defaults():
    if busy:return
    _apply({})
    _save_settings({})
    scroll.scroll_vertical=0

func _validate_range(_value=null):
    var invalid=controls.first.value>controls.last.value
    get_ok_button().disabled=invalid
    status.text="The last frame must be at or after the first." if invalid else "Loop count 0 repeats forever. Use −1 to play once."
    if busy:return


func _choose():
    if busy:return
    for c in controls.values():
        if c is DragField and c.is_editing():c.editor_focus_exited()
    if controls.first.value>controls.last.value:
        status.text="The last frame must be at or after the first."
        return
    var dialog=FileDialog.new()
    dialog.use_native_dialog=true
    add_child(dialog)
    dialog.file_mode=FileDialog.FILE_MODE_SAVE_FILE
    dialog.access=FileDialog.ACCESS_FILESYSTEM
    dialog.add_filter("*."+ext,ext.to_upper())
    dialog.current_file="Animation."+ext
    dialog.file_selected.connect(func(path):
        dialog.queue_free()
        if path.get_extension().to_lower()!=ext:
            status.text="Choose a file ending in ."+ext
            return
        await render(path))
    dialog.canceled.connect(dialog.queue_free)
    dialog.popup_centered_ratio(0.72)


func render(path):
    if busy:return false
    var values=_values()
    if values.first>values.last:return false
    busy=true
    get_ok_button().disabled=true
    restore.disabled=true
    scroll.hide()
    export_job=Encoder.new()
    add_child(export_job)
    var error=await export_job.run(doc,ext,values,status,path)
    export_job.queue_free()
    busy=false
    if error=="" and not stopped:_save_settings(values)
    if stopped or error=="":
        hide()
        queue_free()
    else:
        scroll.show()
        status.text=error
        restore.disabled=false
        get_ok_button().disabled=false
    return error=="" and not stopped
