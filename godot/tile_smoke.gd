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
    var toggle = fx.find_children("*","CheckBox",true,false).filter(func(b):return b.text=="Tile")[0]
    assert(toggle.is_visible_in_tree())
    toggle.button_pressed = true
    await settle()
    var panel = fx.find_child("TileSettings",true,false)
    var pattern = panel.find_children("*","OptionButton",true,false)[0]
    var fields = panel.find_children("*","DragField",true,false)
    assert(panel.visible and fields.size()==7)
    var props = doc.timeline_properties().filter(func(p):return p[0]>=216)
    assert(props.size()==8 and props[0][3] and props[0][7].size()==9)
    var hashes = []
    fields[0].value=100
    for mode in pattern.item_count:
        pattern.select(mode)
        pattern.item_selected.emit(mode)
        await settle()
        var result = doc.flatten()
        assert(doc.active_pixels()==im.get_data())
        assert(hash(result) not in hashes)
        hashes.append(hash(result))
        if mode==0:
            assert(result.slice(0,48)==result.slice(48,96))
            assert(result[3]==255)
    print("NINE TILE PATTERNS PASS")
    pattern.select(1)
    pattern.item_selected.emit(1)
    for i in fields.size():
        fields[i].value=[85,4,7,-5,8,20,33][i]
    await settle()
    var key = panel.find_child("Key220",true,false)
    key.pressed.emit()
    pages.current_tab = 2
    await settle()
    assert("Tile" in grid.get_child(0).text)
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
    var path = "/tmp/gdpaint-tile-smoke.gdpaint"
    main.save_project(path)
    main.close_project()
    main.open_project(path)
    await settle()
    doc=canvas.document
    assert(doc.flatten()==mid)
    doc.timeline_seek(0)
    assert(doc.flatten()==start)
    doc.timeline_seek(8)
    assert(doc.flatten()==end)
    print("TILE KEYFRAMES AND PROJECT PASS")
    fx.edit_shaders(false,"Layer")
    pages.current_tab=1
    await settle()
    var gradient=fx.find_children("*","CheckBox",true,false).filter(func(b):return b.text=="Gradient")[0]
    gradient.button_pressed=true
    pages.current_tab=2
    await settle()
    assert("Gradient" in grid.get_child(0).text and "Tile" in grid.get_child(1).text)
    var before=doc.flatten()
    var mouse=InputEventMouseButton.new()
    mouse.button_index=1
    mouse.pressed=true
    fx._order_input(mouse,1)
    var move=InputEventMouseMotion.new()
    move.button_mask=1
    move.position=grid.get_child(0).get_global_rect().get_center()-grid.get_child(1).global_position
    fx._order_input(move,1)
    mouse.pressed=false
    fx._order_input(mouse,1)
    await settle()
    assert("Tile" in grid.get_child(0).text and doc.flatten()!=before)
    var reordered=doc.flatten()
    fx._apply_all()
    await settle()
    assert(doc.flatten()==reordered and doc.filter_settings()[1].is_empty())
    print("TILE ORDER AND BAKE PASS")
    quit()
