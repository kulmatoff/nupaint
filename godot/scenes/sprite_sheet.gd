extends ConfirmationDialog

var doc
var groups=[]
var layout_choice=OptionButton.new()
var columns=DragField.new()
var status=Label.new()
var busy=false
var cancelled=false
var settings={}

func setup(document):
    doc=document
    groups=doc.frame_groups()
    if doc.export_settings:
        var saved=JSON.parse_string(doc.export_settings)
        if saved is Dictionary:settings=saved
    var prefs=settings.get("sheet",{})
    if not prefs is Dictionary:prefs={}
    title="Export sprite sheet"
    dialog_hide_on_ok=false
    ok_button_text="Export PNG…"
    var box=VBoxContainer.new()
    add_child(box)
    var row=HBoxContainer.new()
    box.add_child(row)
    var count=doc.timeline_time().y
    var label=Label.new()
    label.text="Layout" if groups else "Frames per row"
    row.add_child(label)
    row.add_child(layout_choice)
    layout_choice.visible=not groups.is_empty()
    layout_choice.add_item("One row per group")
    layout_choice.add_item("One column per group")
    layout_choice.select(1 if prefs.get("vertical",false) else 0)
    layout_choice.item_selected.connect(func(_i):_update())
    columns.min_value=1
    columns.max_value=count
    columns.precision=0
    columns.step=1
    columns.custom_minimum_size=Vector2(80,28)
    row.add_child(columns)
    columns.visible=groups.is_empty()
    columns.value=clampi(int(prefs.get("columns",ceil(sqrt(count)))),1,count)
    columns.value_changed.connect(func(_v):_update())
    box.add_child(status)
    confirmed.connect(_choose)
    canceled.connect(func():
        cancelled=true
        if not busy:queue_free())
    _update()
    popup_centered(Vector2i(380,150))

# Each entry holds the timeline frame and its destination cell.
func _cells():
    var cells=[]
    if groups:
        for i in groups.size():
            var g=groups[i]
            for f in range(g[1],g[2]+1):
                var offset=f-g[1]
                cells.append(Vector3i(f,i,offset) if layout_choice.selected else Vector3i(f,offset,i))
    else:
        var across=int(columns.value)
        for f in doc.timeline_time().y:
            cells.append(Vector3i(f,f%across,f/across))
    return cells

func _dimensions(cells):
    var w=0
    var h=0
    for cell in cells:
        w=maxi(w,cell.y+1)
        h=maxi(h,cell.z+1)
    return Vector2i(w*doc.document_width(),h*doc.document_height())

func _valid(size_px):
    return size_px.x<=16384 and size_px.y<=16384 and size_px.x*size_px.y<=67108864

func _update():
    var cells=_cells()
    var dims=_dimensions(cells)
    status.text="%d frames  •  %d × %d px"%[cells.size(),dims.x,dims.y]
    if groups:status.text+="\nOnly grouped frames are included."
    if not _valid(dims):status.text+="\nToo large. Limit each side to 16,384 px and total to 64 MP."
    get_ok_button().disabled=busy or not _valid(dims)

func _choose():
    var picker=FileDialog.new()
    picker.use_native_dialog=true
    picker.file_mode=FileDialog.FILE_MODE_SAVE_FILE
    picker.access=FileDialog.ACCESS_FILESYSTEM
    picker.add_filter("*.png","PNG sprite sheet")
    picker.current_file="sprites.png"
    add_child(picker)
    picker.canceled.connect(picker.queue_free)
    picker.file_selected.connect(func(path):
        picker.queue_free()
        render(path if path.to_lower().ends_with(".png") else path+".png"))
    picker.popup_centered_clamped(Vector2i(760,500),0.8)

func render(path):
    var cells=_cells()
    var dims=_dimensions(cells)
    if busy or not _valid(dims):return
    busy=true
    get_ok_button().disabled=true
    layout_choice.disabled=true
    columns.mouse_filter=Control.MOUSE_FILTER_IGNORE
    var snapshot=doc.timeline_snapshot()
    var w=snapshot.document_width()
    var h=snapshot.document_height()
    var sheet=Image.create_empty(dims.x,dims.y,false,Image.FORMAT_RGBA8)
    sheet.fill(Color.TRANSPARENT)
    var tick=Time.get_ticks_msec()
    for i in cells.size():
        var cell=cells[i]
        snapshot.timeline_seek(cell.x)
        var frame=Image.create_from_data(w,h,false,Image.FORMAT_RGBA8,snapshot.flatten())
        sheet.blit_rect(frame,Rect2i(0,0,w,h),Vector2i(cell.y*w,cell.z*h))
        if Time.get_ticks_msec()-tick>32:
            status.text="Rendering %d / %d"%[i+1,cells.size()]
            await get_tree().process_frame
            if cancelled:
                queue_free()
                return
            tick=Time.get_ticks_msec()
    var error=sheet.save_png(path)
    busy=false
    if error==OK:
        settings.sheet={"vertical":layout_choice.selected==1,"columns":int(columns.value)}
        doc.export_settings=JSON.stringify(settings)
        hide()
        queue_free()
    else:
        status.text="Could not save PNG. "+error_string(error)
        layout_choice.disabled=false
        columns.mouse_filter=Control.MOUSE_FILTER_STOP
        get_ok_button().disabled=false
