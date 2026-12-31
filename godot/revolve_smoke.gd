extends SceneTree

func _initialize(): run.call_deferred()
func settle():
    for i in 5: await process_frame

func run():
    root.size = Vector2i(1280,800)
    var main = load("res://scenes/main.tscn").instantiate()
    root.add_child(main)
    await settle()
    var canvas = main.get_node("%PaintCanvas")
    var fx = main.get_node("%Shaders")
    var pages = fx.find_children("*","TabBar",true,false)[0]
    var grid = fx.find_child("ShaderOrder",true,false)
    canvas.new_document(96,64,false)
    var doc = canvas.document
    var im = Image.create_empty(96,64,false,Image.FORMAT_RGBA8)
    im.fill_rect(Rect2i(16,16,12,8),Color.RED)
    im.fill_rect(Rect2i(16,16,4,5),Color.BLUE)
    im.fill_rect(Rect2i(20,20,5,4),Color(0,1,0,0.5))
    doc.set_layer_pixels(im.get_data())
    doc.timeline_edit("length",9,[])
    doc.timeline_seek(0)
    fx.edit_shaders(false,"Layer")
    pages.current_tab = 0
    await settle()
    var toggle = fx.find_children("*","CheckBox",true,false).filter(func(b):return b.text=="3D Revolve")[0]
    assert(toggle.is_visible_in_tree())
    toggle.button_pressed = true
    await settle()
    var panel = fx.find_child("RevolveSettings",true,false)
    var profile = panel.find_children("*","OptionButton",true,false)[0]
    var fields = panel.find_children("*","DragField",true,false)
    assert(panel.visible and fields.size()==7)
    var props = doc.timeline_properties().filter(func(p):return p[0]>=232)
    assert(props.size()==8 and props[0][3] and props[0][7].size()==3)
    profile.select(2)
    profile.item_selected.emit(2)
    for i in fields.size():
        fields[i].value=[50,85,90,-5,8,20,33][i]
    await settle()
    var key = panel.find_child("Key236",true,false)
    key.pressed.emit()
    pages.current_tab = 2
    await settle()
    assert("3D Revolve" in grid.get_child(0).text)
    var start = doc.flatten()
    fx.hide()
    await settle()
    doc.timeline_seek(8)
    fx.edit_shaders(false,"Layer")
    await settle()
    assert(pages.current_tab==2 and fields[6].value==33)
    pages.current_tab = 0
    assert(panel.visible)
    fields[3].value = 14
    await settle()
    var end = doc.flatten()
    fx.hide()
    await settle()
    doc.timeline_seek(4)
    var mid = doc.flatten()
    assert(mid!=start and mid!=end and start!=end)
    var path = ProjectSettings.globalize_path("user://revolve-smoke.gdpaint")
    main.save_project(path)
    main.close_project()
    main.open_project(path)
    await settle()
    doc=canvas.document
    assert(doc.flatten()==mid)
    print("REVOLVE PASS")
    quit()
